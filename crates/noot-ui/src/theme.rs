//! Colours, type and surfaces. Widgets take all of these from here and hold none of their own.

use egui::epaint::text::{FontData, FontDefinitions, FontTweak, LayoutJob, TextFormat, VariationCoords};
use egui::epaint::{Mesh, Shadow};
use egui::{
    Align2, Color32, ColorImage, Context, FontFamily, FontId, Id, Painter, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, TextureHandle, TextureOptions, TextureWrapMode, Ui, pos2, vec2,
};
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

pub struct Theme {
    /// Metal, from the lightest shade to the darkest.
    pub m: [Color32; 6],
    /// Text, from the strongest to the faintest.
    pub ink: [Color32; 4],
    pub well: Color32,
    pub well2: Color32,
    pub line: Color32,
    pub line2: Color32,
    /// The light edge and the shadow that give a surface its depth.
    pub hi: Color32,
    pub lo: Color32,
    pub accent: Color32,
    pub accent2: Color32,
    pub sel: Color32,
    pub sel2: Color32,
    pub rec: Color32,
    pub audio: Color32,
    /// Note links.
    pub note: Color32,
    /// Control links, and the ring on a knob that something is moving.
    pub control: Color32,
    pub lcd: Color32,
    pub lcd_ink: Color32,
    pub lcd_dim: Color32,
    /// A raised button, top and bottom.
    pub cap: [Color32; 2],
    /// How strongly the top of a metal surface catches the light.
    pub sheen: u8,
    pub empty_cell: Color32,
    pub volume: Color32,
    pub effect: Color32,
    pub dots: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const fn white(alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha)
}

pub const LIGHT: Theme = Theme {
    m: [rgb(0xeef0f2), rgb(0xe3e6e9), rgb(0xd6dade), rgb(0xc6cbd0), rgb(0xaeb4bb), rgb(0x8c949d)],
    ink: [rgb(0x1e2329), rgb(0x3a424a), rgb(0x4e5761), rgb(0x6b757f)],
    well: rgb(0xf4f5f7),
    well2: rgb(0xeaedf0),
    line: rgb(0xd5dade),
    line2: rgb(0xc2c8ce),
    hi: white(230),
    lo: Color32::from_rgba_premultiplied(6, 8, 10, 51),
    accent: rgb(0xe0661a),
    accent2: rgb(0xf7dcc8),
    sel: rgb(0x2a76c6),
    sel2: rgb(0xd3e4f6),
    rec: rgb(0xd23b30),
    audio: rgb(0x4b5661),
    note: rgb(0x2e9a57),
    control: rgb(0x7a56c9),
    lcd: rgb(0x1f2428),
    lcd_ink: rgb(0xffbb6e),
    lcd_dim: rgb(0x9a7a55),
    cap: [rgb(0xfafbfc), rgb(0xdfe3e7)],
    sheen: 102,
    empty_cell: rgb(0xb5bcc4),
    volume: rgb(0x23834c),
    effect: rgb(0xb0500f),
    dots: Color32::from_rgba_premultiplied(9, 12, 15, 61),
};

pub const DARK: Theme = Theme {
    m: [rgb(0x40464d), rgb(0x373c42), rgb(0x2d3237), rgb(0x25292e), rgb(0x16191c), rgb(0x59616a)],
    ink: [rgb(0xeceff2), rgb(0xcfd4d9), rgb(0xaeb6be), rgb(0x8c959e)],
    well: rgb(0x1a1d21),
    well2: rgb(0x202428),
    line: rgb(0x2c3136),
    line2: rgb(0x3a4047),
    hi: white(23),
    lo: Color32::from_black_alpha(140),
    accent2: rgb(0x5a3519),
    sel2: rgb(0x1f3d5c),
    audio: rgb(0xaab3bc),
    note: rgb(0x5fc98a),
    control: rgb(0xb7a1f2),
    cap: [rgb(0x4b5259), rgb(0x33383e)],
    sheen: 13,
    empty_cell: rgb(0x4d555d),
    volume: rgb(0x4fbf7f),
    effect: rgb(0xe8884a),
    dots: white(34),
    ..LIGHT
};

/// `share` of `a` over `b`.
pub fn mix(a: Color32, share: f32, b: Color32) -> Color32 {
    b.lerp_to_gamma(a, share)
}

/// The weight text has when the user asks for heavier text than Light.
const REGULAR: f32 = 400.0;

/// The built-in fonts: Montserrat Light for everything, Inconsolata where columns must line up.
pub fn install_fonts(ctx: &Context) {
    install(ctx, BODY.weight);
}

/// Swaps Light for Regular across the program, or back. What is heavier for emphasis stays
/// as it is.
pub fn set_weight(ctx: &Context, heavier: bool) {
    install(ctx, if heavier { REGULAR } else { BODY.weight });
    ctx.data_mut(|data| data.insert_temp(Id::unique("heavier text"), heavier));
}

fn install(ctx: &Context, weight: f32) {
    let montserrat = FontData::from_static(include_bytes!("../fonts/Montserrat.ttf"))
        .tweak(FontTweak { coords: VariationCoords::new([("wght", weight)]), ..Default::default() });
    // Scaled so that its columns are as wide as the mockups were laid out for.
    let inconsolata = FontData::from_static(include_bytes!("../fonts/Inconsolata.ttf"))
        .tweak(FontTweak { scale: 1.204, ..Default::default() });
    let mut fonts = FontDefinitions::empty();
    fonts.font_data.insert("Montserrat".into(), Arc::new(montserrat));
    fonts.font_data.insert("Inconsolata".into(), Arc::new(inconsolata));
    fonts.families.insert(FontFamily::Proportional, vec!["Montserrat".into()]);
    fonts.families.insert(FontFamily::Monospace, vec!["Inconsolata".into()]);
    ctx.set_fonts(fonts);
}

/// A kind of text: size in points, weight (300 is Light), and letter spacing as a share of the size.
#[derive(Clone, Copy)]
pub struct Type {
    pub size: f32,
    pub weight: f32,
    pub mono: bool,
    pub spacing: f32,
}

pub const BODY: Type = Type { size: 12.0, weight: 300.0, mono: false, spacing: 0.0 };
pub const STRONG: Type = Type { weight: 500.0, ..BODY };
pub const SMALL: Type = Type { size: 9.5, ..BODY };
pub const CAPS: Type = Type { size: 9.5, weight: 500.0, mono: false, spacing: 0.06 };
pub const MONO: Type = Type { size: 10.5, weight: 400.0, mono: true, spacing: 0.0 };
pub const CELL: Type = Type { size: 14.0, ..MONO };

impl Type {
    pub const fn size(self, size: f32) -> Self {
        Self { size, ..self }
    }
}

fn job(painter: &Painter, text: &str, kind: Type, colour: Color32) -> LayoutJob {
    let heavier = painter.ctx().data(|data| data.get_temp(Id::unique("heavier text"))).unwrap_or(false);
    let weight = if heavier { kind.weight.max(REGULAR) } else { kind.weight };
    let format = TextFormat {
        font_id: FontId::new(kind.size, if kind.mono { FontFamily::Monospace } else { FontFamily::Proportional }),
        extra_letter_spacing: kind.spacing * kind.size,
        color: colour,
        coords: VariationCoords::new([("wght", weight)]),
        ..Default::default()
    };
    LayoutJob::single_section(text.to_owned(), format)
}

fn lay_out(painter: &Painter, text: &str, kind: Type, colour: Color32) -> Arc<egui::Galley> {
    painter.layout_job(job(painter, text, kind, colour))
}

/// Text laid out in no more than this many lines of this width: what does not fit is left out.
fn laid_within(painter: &Painter, mut job: LayoutJob, wide: f32, lines: usize) -> Arc<egui::Galley> {
    job.wrap = egui::text::TextWrapping {
        max_width: wide,
        max_rows: lines,
        break_anywhere: lines == 1,
        overflow_character: None,
    };
    painter.layout_job(job)
}

/// True if all of the text fits in this many lines of this width.
pub fn fits_within(painter: &Painter, text: &str, kind: Type, wide: f32, lines: usize) -> bool {
    !laid_within(painter, job(painter, text, kind, Color32::TRANSPARENT), wide, lines).elided
}

/// Draws text in no more than this many lines of this width. True if that is all of it.
#[allow(clippy::too_many_arguments)]
pub fn text_within(
    painter: &Painter,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    kind: Type,
    colour: Color32,
    wide: f32,
    lines: usize,
) -> bool {
    let mut job = job(painter, text, kind, colour);
    job.halign = anchor.x();
    let galley = laid_within(painter, job, wide, lines);
    let rect = anchor.anchor_size(pos, galley.size());
    let all = !galley.elided;
    painter.galley(rect.min - galley.rect.min.to_vec2(), galley, colour);
    all
}

/// Draws a short name in a place that is `wide`, whole: in one line if it fits, or else in
/// two, and in smaller type if it does not fit like that either. No word is broken. True if
/// that is all of it: a name that fits in no way is cut off, in the smallest type.
pub fn name_within(
    painter: &Painter,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    kind: Type,
    colour: Color32,
    wide: f32,
) -> bool {
    const SMALLEST: f32 = 6.0;
    let laid_out = |size: f32, break_anywhere: bool| {
        let mut job = job(painter, text, kind.size(size), colour);
        job.wrap = egui::text::TextWrapping { max_width: wide, max_rows: 2, break_anywhere, overflow_character: None };
        job.halign = anchor.x();
        painter.layout_job(job)
    };
    // A word that is too wide for a line is broken by the layout, which shows in its rows.
    let whole = |galley: &egui::Galley| {
        let rows: Vec<String> = galley.rows.iter().map(|row| row.text().trim().to_owned()).collect();
        !galley.elided && rows.join(" ") == text
    };
    let sizes = (0..).map(|step| kind.size - step as f32 * 0.5).take_while(|size| *size >= SMALLEST);
    let fits = sizes.map(|size| laid_out(size, false)).find(|galley| whole(galley));
    let all = fits.is_some();
    let galley = fits.unwrap_or_else(|| laid_out(SMALLEST, true));
    let rect = anchor.anchor_size(pos, galley.size());
    painter.galley(rect.min - galley.rect.min.to_vec2(), galley, colour);
    all
}

/// Draws one line of text with `anchor` of it at `pos`. Returns where it went.
pub fn text(painter: &Painter, pos: Pos2, anchor: Align2, text: &str, kind: Type, colour: Color32) -> Rect {
    let galley = lay_out(painter, text, kind, colour);
    let rect = anchor.anchor_size(pos, galley.size());
    painter.galley(rect.min, galley, colour);
    rect
}

/// Draws one line of text on its side, to be read upwards, with its middle at `centre`.
pub fn text_upwards(painter: &Painter, centre: Pos2, text: &str, kind: Type, colour: Color32) {
    let galley = lay_out(painter, text, kind, colour);
    let from = centre + vec2(-galley.size().y, galley.size().x) / 2.0;
    painter.add(egui::epaint::TextShape::new(from, galley, colour).with_angle(-std::f32::consts::FRAC_PI_2));
}

/// The textures that are tiled over large areas.
pub struct Surfaces {
    brush: TextureHandle,
    dots: TextureHandle,
}

const BRUSH: [usize; 2] = [600, 200];
const DOT_GRID: usize = 24;

impl Surfaces {
    pub fn new(ctx: &Context) -> Self {
        let tiled = TextureOptions { wrap_mode: TextureWrapMode::Repeat, ..TextureOptions::LINEAR };
        Self {
            brush: ctx.load_texture("brush", ColorImage::from_rgba_unmultiplied(BRUSH, &brush_pixels()), tiled),
            dots: ctx.load_texture("dots", ColorImage::from_rgba_unmultiplied([DOT_GRID; 2], &dot_pixels()), tiled),
        }
    }

    /// Brushed metal: the base colour, fine streaks along it, and light caught at the top.
    pub fn metal(&self, painter: &Painter, rect: Rect, theme: &Theme) {
        painter.rect_filled(rect, 0.0, theme.m[2]);
        self.tile(painter, &self.brush, rect, vec2(BRUSH[0] as f32, BRUSH[1] as f32), Color32::WHITE);
        let sheen = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.min.y + rect.height() * 0.6));
        gradient(painter, sheen, 0.0, Color32::from_white_alpha(theme.sheen), Color32::TRANSPARENT);
    }

    /// The dotted floor that modules stand on.
    pub fn dotted(&self, painter: &Painter, rect: Rect, theme: &Theme) {
        painter.rect_filled(rect, 0.0, theme.well2);
        self.tile(painter, &self.dots, rect, vec2(DOT_GRID as f32, DOT_GRID as f32), theme.dots);
    }

    fn tile(&self, painter: &Painter, texture: &TextureHandle, rect: Rect, size: egui::Vec2, tint: Color32) {
        let uv = Rect::from_min_size(Pos2::ZERO, rect.size() / size);
        painter.image(texture.id(), rect, uv, tint);
    }
}

/// A number from 0 to 1 that depends only on `n`.
fn noise(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x & 0xffff) as f32 / 65535.0
}

/// Streaks that are long from side to side and one pixel thin, and that tile without a seam.
fn brush_pixels() -> Vec<u8> {
    let [width, height] = BRUSH;
    let mut pixels = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            // Two layers of smooth noise along the row, 3 and 7 waves to the tile.
            let layer = |waves: usize, seed: u32| {
                let at = x as f32 * waves as f32 / width as f32;
                let point = |i: usize| noise(seed + (y * 16 + i % waves) as u32);
                let t = at.fract() * at.fract() * (3.0 - 2.0 * at.fract());
                point(at as usize) * (1.0 - t) + point(at as usize + 1) * t
            };
            let streak = (layer(3, 0) * 2.0 + layer(7, 50_000)) / 3.0;
            let alpha = ((streak - 0.5) * 0.22 + 0.03).clamp(0.0, 1.0);
            pixels.extend_from_slice(&[31, 38, 51, (alpha * 255.0) as u8]);
        }
    }
    pixels
}

/// One soft white dot in the middle of the square, to be tinted.
fn dot_pixels() -> Vec<u8> {
    let centre = DOT_GRID as f32 / 2.0;
    let mut pixels = Vec::with_capacity(DOT_GRID * DOT_GRID * 4);
    for y in 0..DOT_GRID {
        for x in 0..DOT_GRID {
            let distance = ((x as f32 + 0.5 - centre).powi(2) + (y as f32 + 0.5 - centre).powi(2)).sqrt();
            let alpha = (1.6 - distance).clamp(0.0, 1.0);
            pixels.extend_from_slice(&[255, 255, 255, (alpha * 255.0) as u8]);
        }
    }
    pixels
}

/// A rounded shape filled with `top` fading to `bottom`.
pub fn gradient(painter: &Painter, rect: Rect, radius: f32, top: Color32, bottom: Color32) {
    let radius = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let mut mesh = Mesh::default();
    let colour = |y: f32| top.lerp_to_gamma(bottom, (y - rect.top()) / rect.height());
    mesh.colored_vertex(rect.center(), colour(rect.center().y));
    let inner = rect.shrink(radius);
    let corners = [inner.right_bottom(), inner.left_bottom(), inner.left_top(), inner.right_top()];
    let steps = if radius > 0.0 { 6 } else { 0 };
    for (i, corner) in corners.into_iter().enumerate() {
        for step in 0..=steps {
            let angle = (i as f32 + step as f32 / steps.max(1) as f32) * FRAC_PI_2;
            let point = corner + radius * vec2(angle.cos(), angle.sin());
            mesh.colored_vertex(point, colour(point.y));
        }
    }
    let rim = mesh.vertices.len() as u32 - 1;
    for i in 0..rim {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % rim);
    }
    painter.add(mesh);
}

/// A raised button face.
pub fn cap(painter: &Painter, rect: Rect, radius: f32, theme: &Theme) {
    painter.add(Shadow { offset: [0, 1], blur: 1, spread: 0, color: theme.lo }.as_shape(rect, radius));
    gradient(painter, rect, radius, theme.cap[0], theme.cap[1]);
    painter.rect_stroke(rect, radius, Stroke::new(1.0, theme.m[4]), StrokeKind::Inside);
    painter.hline(rect.x_range().shrink(radius), rect.top() + 1.5, Stroke::new(1.0, theme.hi));
}

/// A sunken area that things sit in.
pub fn well(painter: &Painter, rect: Rect, radius: f32, fill: Color32, theme: &Theme) {
    painter.rect_filled(rect, radius, fill);
    let shade = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.min.y + 4.0)).shrink2(vec2(radius / 2.0, 0.0));
    gradient(painter, shade, 0.0, theme.lo, Color32::TRANSPARENT);
    painter.hline(rect.x_range().shrink(radius), rect.bottom() + 0.5, Stroke::new(1.0, theme.hi));
}

/// How wide a line of text is.
pub fn width(painter: &Painter, line: &str, kind: Type) -> f32 {
    lay_out(painter, line, kind, Color32::TRANSPARENT).size().x
}

/// The colours a module can have.
pub const PALETTE: [u32; 8] = [0x3f7fc4, 0xc8683a, 0x3f9a6b, 0x8a5fc0, 0xc2a23a, 0xc24a6a, 0x3aa3ad, 0x7a8591];

/// A colour as the project stores it, 0xRRGGBB.
pub fn colour(hex: u32) -> Color32 {
    rgb(hex)
}

/// Makes the toolkit's own parts (text fields, scroll bars, pop-ups) fit the theme.
pub fn apply(ctx: &Context, theme: &Theme, dark: bool) {
    let mut visuals = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    visuals.override_text_color = Some(theme.ink[0]);
    visuals.extreme_bg_color = theme.well;
    visuals.selection.bg_fill = theme.sel2;
    visuals.selection.stroke = Stroke::new(1.0, theme.sel);
    visuals.window_fill = theme.m[0];
    visuals.panel_fill = theme.m[1];
    visuals.window_stroke = Stroke::new(1.0, theme.m[4]);
    ctx.set_visuals(visuals);
}

/// A push button. `lit` shows it switched on: filled, underlined and in stronger type, so
/// that it is told apart by more than its colour.
pub fn button(ui: &Ui, id: Id, rect: Rect, label: &str, lit: bool, theme: &Theme) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    let painter = ui.painter();
    cap(painter, rect, 5.0, theme);
    if lit {
        painter.rect_filled(rect.shrink(1.0), 4.0, theme.accent2);
        let bar = Rect::from_min_max(
            pos2(rect.left() + 4.0, rect.bottom() - 3.5),
            pos2(rect.right() - 4.0, rect.bottom() - 1.5),
        );
        painter.rect_filled(bar, 1.0, theme.accent);
    } else if response.hovered() {
        painter.rect_filled(rect.shrink(1.0), 4.0, theme.hi);
    }
    // A label that is wider than the button is cut off inside it.
    let kind = if lit { STRONG } else { BODY };
    text_within(painter, rect.center(), Align2::CENTER_CENTER, label, kind, theme.ink[0], rect.width() - 6.0, 1);
    response
}

/// What a button that is held is told in this frame, if anything: whether it is on, and
/// whether that is the end of the press. It is on for as long as the left button of the
/// mouse is down on it, however long that is and wherever the pointer goes. With Shift held
/// at the press, it stays on when the mouse lets go: the next press without Shift ends that.
pub fn held(ui: &Ui, button: &Response) -> Option<(bool, bool)> {
    // To egui, a widget that senses a click alone is no longer pressed after 0.8 seconds.
    let button = button.interact(Sense::drag());
    let down = button.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down());
    let id = button.id.with("held");
    let keeps: Option<bool> = ui.data(|d| d.get_temp(id));
    let shift = ui.input(|i| i.modifiers.shift);
    match (keeps, down) {
        (None, true) => {
            ui.data_mut(|d| d.insert_temp(id, shift));
            Some((true, false))
        }
        (Some(keeps), false) => {
            ui.data_mut(|d| d.remove_temp::<bool>(id));
            Some((keeps, true))
        }
        // A tap: the button of the mouse went down and up before this frame was drawn.
        (None, false) if button.clicked() => Some((shift, true)),
        _ => None,
    }
}

/// A button with no face until the pointer is over it.
pub fn flat_button(ui: &Ui, id: Id, rect: Rect, label: &str, theme: &Theme) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    if response.hovered() {
        well(ui.painter(), rect, 5.0, theme.m[3], theme);
    }
    text(ui.painter(), rect.center(), Align2::CENTER_CENTER, label, BODY, theme.ink[1]);
    response
}

/// A group of choices, one of them raised. Returns the one that was clicked.
pub fn segmented(ui: &Ui, at: Pos2, choices: &[&str], chosen: usize, theme: &Theme) -> Option<usize> {
    let widths: Vec<f32> = choices.iter().map(|c| width(ui.painter(), c, STRONG) + 20.0).collect();
    let rect = Rect::from_min_size(at, vec2(widths.iter().sum::<f32>() + 4.0, 26.0));
    well(ui.painter(), rect, 7.0, theme.m[3], theme);
    let mut clicked = None;
    let mut x = rect.left() + 2.0;
    for (i, (choice, width)) in choices.iter().zip(widths).enumerate() {
        let part = Rect::from_min_size(pos2(x, rect.top() + 2.0), vec2(width, 22.0));
        if i == chosen {
            cap(ui.painter(), part, 5.0, theme);
        }
        let (kind, colour) = if i == chosen { (STRONG, theme.ink[0]) } else { (BODY, theme.ink[1]) };
        text(ui.painter(), part.center(), Align2::CENTER_CENTER, choice, kind, colour);
        if ui.interact(part, ui.scope_id().with((choices[0], at.x as i32, at.y as i32, i)), Sense::click()).clicked() {
            clicked = Some(i);
        }
        x += width;
    }
    clicked
}

/// How wide `segmented` draws these choices.
pub fn segmented_width(painter: &Painter, choices: &[&str]) -> f32 {
    choices.iter().map(|c| width(painter, c, STRONG) + 20.0).sum::<f32>() + 4.0
}

/// A value with a button to each side of it. Returns -1 or 1 when one of them is clicked.
pub fn stepper(ui: &Ui, id: Id, at: Pos2, value: &str, theme: &Theme) -> i32 {
    stepper_of(ui, id, at, value, 40.0, theme)
}

/// As `stepper`, with a place for the value that is `wide`: for values that are words. It
/// is that much wider than `STEPPER` over 40.
pub fn stepper_of(ui: &Ui, id: Id, at: Pos2, value: &str, wide: f32, theme: &Theme) -> i32 {
    let part = |n: f32, wide: f32| Rect::from_min_size(pos2(at.x + n, at.y), vec2(wide, 24.0));
    let less = button(ui, id.with("less"), part(0.0, 22.0), "-", false, theme).clicked();
    well(ui.painter(), part(24.0, wide), 5.0, theme.well, theme);
    text(ui.painter(), part(24.0, wide).center(), Align2::CENTER_CENTER, value, MONO.size(12.0), theme.ink[0]);
    let more = button(ui, id.with("more"), part(26.0 + wide, 22.0), "+", false, theme).clicked();
    more as i32 - less as i32
}

pub const STEPPER: f32 = 88.0;

/// A stepper whose value can be typed as well: a click on it puts the cursor in it. `buttons`
/// are the words on its two buttons. Gives the step, and what was typed, as `text_field` does.
pub fn stepper_typed(
    ui: &mut Ui,
    id: Id,
    at: Pos2,
    value: &str,
    buttons: [&str; 2],
    editing: &mut Option<(Id, String)>,
    theme: &Theme,
) -> (i32, Option<String>) {
    let part = |n: f32, wide: f32| Rect::from_min_size(pos2(at.x + n, at.y), vec2(wide, 24.0));
    let less = button(ui, id.with("less"), part(0.0, 22.0), buttons[0], false, theme).clicked();
    let font = FontId::monospace(12.0);
    let typed = field(ui, id.with("typed"), part(24.0, 40.0), value, editing, font, Align2::CENTER_CENTER);
    let more = button(ui, id.with("more"), part(66.0, 22.0), buttons[1], false, theme).clicked();
    (more as i32 - less as i32, typed)
}

/// A line of text to edit. Gives the new text once: when Enter is pressed or the field is left.
/// Escape leaves it as it was.
pub fn text_field(
    ui: &mut Ui,
    id: Id,
    rect: Rect,
    current: &str,
    editing: &mut Option<(Id, String)>,
) -> Option<String> {
    field(ui, id, rect, current, editing, FontId::proportional(12.0), Align2::LEFT_CENTER)
}

fn field(
    ui: &mut Ui,
    id: Id,
    rect: Rect,
    current: &str,
    editing: &mut Option<(Id, String)>,
    font: FontId,
    align: Align2,
) -> Option<String> {
    let mut typed = match editing {
        Some((field, typed)) if *field == id => typed.clone(),
        _ => current.to_owned(),
    };
    let margin = if align == Align2::LEFT_CENTER { vec2(6.0, 4.0) } else { vec2(2.0, 4.0) };
    let field = egui::TextEdit::singleline(&mut typed).id(id).font(font).margin(margin).align(align);
    let response = ui.put(rect, field);
    let of_another = editing.as_ref().is_some_and(|(field, _)| *field != id);
    if response.lost_focus() {
        if !of_another {
            *editing = None;
        }
        let given_up = ui.input(|i| i.key_pressed(egui::Key::Escape));
        return (typed != current && !given_up).then_some(typed);
    }
    // In the frame it gets the keyboard, the field that had it until now may be drawn after
    // this one. What was typed there is left for it to give.
    if response.has_focus() && !(response.gained_focus() && of_another) {
        *editing = Some((id, typed));
    }
    None
}

/// What the user did to a dial.
pub enum Turn {
    /// Turned to here, from 0 to 1. True once the mouse button is let go.
    To(f32, bool),
    /// Double-clicked: back to where the module starts it.
    Reset,
}

/// A dial that is turned by dragging up and down, finely with Shift held.
pub fn dial(ui: &Ui, id: Id, centre: Pos2, at: f32, colour: Color32, theme: &Theme, zoom: f32) -> Option<Turn> {
    dial_with(ui, id, centre, at, colour, theme, zoom).0
}

/// As `dial`, with its place on the screen as well, for a menu to hang on.
#[allow(clippy::too_many_arguments)]
pub fn dial_with(
    ui: &Ui,
    id: Id,
    centre: Pos2,
    at: f32,
    colour: Color32,
    theme: &Theme,
    zoom: f32,
) -> (Option<Turn>, Response) {
    let response = ui.interact(Rect::from_center_size(centre, vec2(30.0, 30.0)), id, Sense::click_and_drag());
    knob(ui.painter(), centre, at, colour, theme, zoom);
    (dragged_to(ui, id, &response, at), response)
}

/// What a drag up or down, or a double click, does to something that stands at `at`, from 0
/// to 1: a dial, or a number that is dragged as a dial is. Finely with Shift held.
pub fn dragged_to(ui: &Ui, id: Id, response: &Response, at: f32) -> Option<Turn> {
    if response.double_clicked() {
        return Some(Turn::Reset);
    }
    if response.dragged() || response.drag_stopped() {
        let whole_turn = if ui.input(|i| i.modifiers.shift) { 1500.0 } else { 150.0 };
        // Counted on from where the drag has got to, not from where the dial stands: a value
        // that moves in steps would never get off its step in a slow drag.
        let from = if response.drag_started() { at } else { ui.data(|d| d.get_temp(id)).unwrap_or(at) };
        let to = (from - response.drag_delta().y / whole_turn).clamp(0.0, 1.0);
        ui.data_mut(|d| d.insert_temp(id, to));
        return Some(Turn::To(to, response.drag_stopped()));
    }
    None
}

/// A row of a menu: a name, with a few words about it on the right. Words that do not fit
/// beside the name go under it, over as many lines as they take. True when it is clicked.
pub fn menu_row(ui: &mut Ui, theme: &Theme, name: &str, about: &str, chosen: bool) -> bool {
    const SIDE: f32 = 10.0;
    let wide = ui.available_width();
    let (ink, faint) = if chosen { (Color32::WHITE, Color32::WHITE) } else { (theme.ink[0], theme.ink[2]) };
    let named = lay_out(ui.painter(), name, BODY, ink);
    let mut words = job(ui.painter(), about, SMALL, faint);
    words.wrap.max_width = wide - 2.0 * SIDE;
    let words = ui.painter().layout_job(words);
    let beside = words.rows.len() <= 1 && named.size().x + words.size().x + 3.0 * SIDE <= wide;
    let high = if beside { 24.0 } else { 24.0 + words.size().y + 4.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(wide, high), Sense::click());
    let painter = ui.painter();
    if chosen {
        painter.rect_filled(rect, 4.0, theme.sel);
    } else if response.hovered() {
        painter.rect_filled(rect, 4.0, theme.hi);
    }
    let at = if beside {
        pos2(rect.right() - SIDE - words.size().x, rect.top() + 12.0 - words.size().y / 2.0)
    } else {
        rect.left_top() + vec2(SIDE, 22.0)
    };
    painter.galley(rect.left_top() + vec2(SIDE, 12.0 - named.size().y / 2.0), named, ink);
    painter.galley(at, words, faint);
    response.clicked()
}

pub fn menu_heading(ui: &mut Ui, theme: &Theme, words: &str) {
    ui.label(egui::RichText::new(words).size(9.5).color(theme.ink[2]));
}

/// The points of an arc round a dial, from one place on its travel to another: 0 is the
/// bottom of the travel and 1 the top, three quarters of a turn on.
fn arc(centre: Pos2, from: f32, to: f32, radius: f32, steps: usize) -> Vec<Pos2> {
    let angle = |v: f32| TAU * (0.375 + 0.75 * v);
    (0..=steps)
        .map(|i| angle(from + (to - from) * i as f32 / steps as f32))
        .map(|a| centre + radius * vec2(a.cos(), a.sin()))
        .collect()
}

/// The ring round a dial that something other than the user is moving: from where the dial
/// is set to where the value is now, with a dot there.
pub fn ring(painter: &Painter, centre: Pos2, set: f32, now: f32, colour: Color32, zoom: f32) {
    let steps = (12.0 * zoom).clamp(5.0, 32.0) as usize;
    painter.line(arc(centre, set, now, 14.5, steps), Stroke::new(2.0, colour));
    painter.circle_filled(arc(centre, now, now, 14.5, 1)[0], 2.5, colour);
}

/// A bar that fills from the left: a level or a load, from 0 to 1.
pub fn bar(painter: &Painter, rect: Rect, share: f32, colour: Color32, theme: &Theme) {
    painter.rect_filled(rect, 2.0, theme.lcd);
    painter.rect_filled(rect.with_max_x(rect.left() + rect.width() * share.clamp(0.0, 1.0)), 2.0, colour);
}

/// A dial. `value` runs from 0 to 1 over three quarters of a turn. `zoom` is how large it is
/// drawn (1 is full size): a small dial is drawn with fewer points.
pub fn knob(painter: &Painter, centre: Pos2, value: f32, colour: Color32, theme: &Theme, zoom: f32) {
    let steps = (12.0 * zoom).clamp(5.0, 32.0) as usize;
    let sweep = |from: f32, to: f32, radius: f32| arc(centre, from, to, radius, steps);
    painter.line(sweep(0.0, 1.0, 11.0), Stroke::new(2.5, theme.line2));
    painter.line(sweep(0.0, value, 11.0), Stroke::new(2.5, colour));
    let face = Rect::from_center_size(centre, vec2(15.0, 15.0));
    gradient(painter, face, 7.5, theme.cap[0], theme.cap[1]);
    painter.circle_stroke(centre, 7.5, Stroke::new(1.0, theme.m[5]));
    let pointer = sweep(value, value, 1.0)[0] - centre;
    painter.line_segment([centre + pointer * 2.0, centre + pointer * 6.5], Stroke::new(1.5, theme.ink[1]));
}
