//! The mixer view of the module editor: the same modules as the graph, drawn as a mixing
//! desk, with the meters of what the sound card is sent beside the outputs.

use crate::graph::{knob_at, turn};
use crate::theme::{self, BODY, CAPS, MONO, SMALL, STRONG, Theme, Turn, mix, text};
use egui::{Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use noot_app::{Action, App, BARS, FLOOR, Flag, OUT, Selected};
use noot_doc::{Document, Dynamics, Group, LinkKind, Module, SILENT};

const STRIP: f32 = 120.0;
const MASTER: f32 = 132.0;
const GAP: f32 = 7.0;
const PAD: f32 = 10.0;
const METERS: f32 = 284.0;
/// The loudness most streaming services play everything at, in LUFS.
const TARGET: f32 = -14.0;
const YELLOW: Color32 = Color32::from_rgb(0xc2, 0xa2, 0x3a);

/// The marks of a fader's scale: the level in dB, how far up the fader it stands, from the
/// bottom (0) to the top (1), and what is written beside it.
const SCALE: [(f32, f32, &str); 7] = [
    (SILENT, 0.0, "-inf"),
    (-48.0, 0.16, "-48"),
    (-24.0, 0.38, "-24"),
    (-12.0, 0.56, "-12"),
    (-6.0, 0.68, "-6"),
    (0.0, 0.8, "0"),
    (6.0, 1.0, "+6"),
];

/// How far up a fader or a meter a level in dB stands, from 0 to 1.
pub fn place(db: f32) -> f32 {
    let db = db.clamp(SILENT, 6.0);
    let above = SCALE.iter().position(|(mark, _, _)| db <= *mark).unwrap().max(1);
    let ((low, from, _), (high, to, _)) = (SCALE[above - 1], SCALE[above]);
    from + (to - from) * (db - low) / (high - low)
}

/// The level in dB that stands this far up a fader.
pub fn level_at(place: f32) -> f32 {
    let place = place.clamp(0.0, 1.0);
    let above = SCALE.iter().position(|(_, at, _)| place <= *at).unwrap().max(1);
    let ((low, from, _), (high, to, _)) = (SCALE[above - 1], SCALE[above]);
    low + (high - low) * (place - from) / (to - from)
}

fn db(level: f32) -> f32 {
    20.0 * level.max(1e-6).log10()
}

pub(crate) fn pan_name(pan: f32) -> String {
    match pan {
        pan if pan < 0.0 => format!("L {:.0}", -pan * 100.0),
        pan if pan > 0.0 => format!("R {:.0}", pan * 100.0),
        _ => "C".into(),
    }
}

pub fn show(ui: &mut Ui, app: &mut App, theme: &Theme) {
    let body = ui.max_rect();
    ui.painter().rect_filled(body, 0.0, theme.m[2]);
    let doc = app.doc().clone();
    let strips = app.strips();
    let of_groups: Vec<Module> = doc.groups.iter().map(|group| as_module(&doc, group)).collect();
    let module =
        |id: &noot_doc::Id| doc.module(*id).map(|module| &**module).or(of_groups.iter().find(|group| group.id == *id));
    let modules: Vec<&Module> = strips.iter().filter_map(module).collect();
    let (outs, others): (Vec<&Module>, Vec<&Module>) = modules.into_iter().partition(|module| module.kind == OUT);
    // Every strip leaves room for as many links as the module with the most has.
    let links_from = |module: &Module| links_of(&doc, module.id).count();
    let rows = others.iter().map(|module| links_from(module)).max().unwrap_or(0).max(1);
    let mut actions = Vec::new();

    let beside = outs.len() as f32 * (MASTER + GAP) + METERS + 2.0 * PAD;
    let right = body.with_min_x((body.right() - beside).max(body.left()));
    let left = body.with_max_x(right.left());
    ui.scope_builder(UiBuilder::new().max_rect(left), |ui| {
        ui.set_clip_rect(left);
        egui::ScrollArea::horizontal().id_salt("strips").auto_shrink(false).show(ui, |ui| {
            let width = others.len() as f32 * (STRIP + GAP) + PAD;
            let (all, _) = ui.allocate_exact_size(vec2(width, left.height() - 12.0), Sense::hover());
            for (i, module) in others.iter().enumerate() {
                let at = all.min + vec2(PAD + i as f32 * (STRIP + GAP), PAD);
                let rect = Rect::from_min_size(at, vec2(STRIP, all.height() - 2.0 * PAD));
                strip(ui, app, theme, &doc, module, rect, rows, &mut actions);
            }
        });
    });

    ui.painter().vline(right.left(), right.y_range(), Stroke::new(1.0, theme.m[4]));
    for (i, module) in outs.iter().enumerate() {
        let at = right.min + vec2(PAD + i as f32 * (MASTER + GAP), PAD);
        let rect = Rect::from_min_size(at, vec2(MASTER, right.height() - 12.0 - 2.0 * PAD));
        strip(ui, app, theme, &doc, module, rect, rows, &mut actions);
    }
    let meters_at = right.right() - METERS - PAD;
    let column = Rect::from_min_max(pos2(meters_at, right.top()), pos2(right.right(), right.bottom()));
    crate::scrolled(ui, column, "meters", METERS_HEIGHT, |ui, at| {
        meters(ui, app, theme, at + vec2(0.0, PAD), &mut actions)
    });
    actions.into_iter().for_each(|action| app.run(action));
}

/// A group as a module, for its strip: it has the same fader, pan and buttons, and no kind.
fn as_module(doc: &Document, group: &Group) -> Module {
    Module {
        id: group.id,
        name: group.name.clone(),
        colour: doc.members(group.id).next().map_or(0x808080, |module| module.colour),
        volume: group.volume,
        pan: group.pan,
        mute: group.mute,
        solo: group.solo,
        bypass: group.bypass,
        ..Module::default()
    }
}

/// The links that the sound of a module goes out by, or that leave a group.
fn links_of(doc: &Document, id: noot_doc::Id) -> impl Iterator<Item = &std::sync::Arc<noot_doc::Link>> {
    let inside = move |module| module == id || doc.groups_of(module).contains(&id);
    doc.links.iter().filter(move |l| l.kind == LinkKind::Audio && inside(l.from) && !inside(l.to))
}

/// One module as a channel of the desk.
#[allow(clippy::too_many_arguments)]
fn strip(
    ui: &Ui,
    app: &App,
    theme: &Theme,
    doc: &Document,
    module: &Module,
    rect: Rect,
    rows: usize,
    actions: &mut Vec<Action>,
) {
    let id = Id::unique(("strip", module.id));
    let painter = ui.painter().with_clip_rect(rect.expand(3.0).intersect(ui.clip_rect()));
    let colour = theme::colour(module.colour);
    let middle = rect.center().x;
    let is_group = doc.group(module.id).is_some();
    let this = if is_group { Selected::Group(module.id) } else { Selected::Module(module.id) };
    if ui.interact(rect, id, Sense::click()).clicked() {
        actions.push(Action::Select(this));
    }
    painter.rect_filled(rect, 8.0, theme.m[0]);
    let head = rect.with_max_y(rect.top() + 38.0);
    let top = CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 };
    painter.rect_filled(head, top, colour);
    painter.rect_filled(head.with_min_y(head.top() + 3.0), 0.0, mix(colour, 0.16, theme.m[1]));
    painter.hline(head.x_range(), head.bottom() - 0.5, Stroke::new(1.0, theme.line2));
    let (at, left) = (head.left_top() + vec2(9.0, 15.0), Align2::LEFT_CENTER);
    theme::text_within(&painter, at, left, &module.name, STRONG, theme.ink[0], head.width() - 18.0, 1);
    let descriptor = app.descriptor(&module.kind);
    let kind = match is_group {
        true => "Group".to_string(),
        false => descriptor.map_or(module.kind.clone(), |d| d.name.as_str().to_string()),
    };
    text(&painter, head.left_top() + vec2(9.0, 29.0), Align2::LEFT_CENTER, &kind, SMALL, theme.ink[2]);

    // The same few knobs as on the module's box in the graph. An output has its fader.
    let params = descriptor.map_or(&[][..], |d| d.params.as_slice());
    let knobs = module.small.iter().filter(|_| module.kind != OUT).filter_map(|p| Some((*p, params.get(*p)?)));
    let knobs: Vec<_> = knobs.take(3).collect();
    let each = rect.width() / knobs.len().max(1) as f32;
    for (i, (index, param)) in knobs.into_iter().enumerate() {
        let centre = pos2(rect.left() + each * (i as f32 + 0.5), head.bottom() + 20.0);
        let turned =
            theme::dial(ui, id.with(("knob", index)), centre, knob_at(module, index, param), colour, theme, 1.0);
        actions.extend(turn(module, index, param, turned));
        crate::graph::moving_ring(&painter, app, theme, module, index, param, centre, 1.0);
        // A long name is written smaller, so that it stays under its own knob.
        let name = param.name.as_str().to_uppercase();
        let size = (7.5 * (each - 4.0) / theme::width(&painter, &name, CAPS.size(7.5))).clamp(5.5, 7.5);
        text(&painter, centre + vec2(0.0, 22.0), Align2::CENTER_CENTER, &name, CAPS.size(size), theme.ink[2]);
    }

    // Where its sound goes. Each link has a volume of its own, which is not the fader.
    let mut y = head.bottom() + 58.0;
    text(&painter, pos2(rect.left() + 8.0, y), Align2::LEFT_CENTER, "LINKS TO", CAPS.size(8.0), theme.ink[2]);
    y += 10.0;
    let row =
        |i: usize| Rect::from_min_size(pos2(rect.left() + 6.0, y + i as f32 * 21.0), vec2(rect.width() - 12.0, 19.0));
    for (i, link) in links_of(doc, module.id).enumerate() {
        let (row, shut) = (row(i), app.gate_shut(link.id));
        let quiet = link.muted || shut;
        let to = doc.module(link.to);
        let chosen = app.view.selected == Selected::Link(link.id);
        painter.rect_filled(row, 4.0, if chosen { theme.sel2 } else { theme.m[2] });
        painter.circle_filled(
            row.left_center() + vec2(8.0, 0.0),
            3.0,
            to.map_or(theme.ink[3], |to| theme::colour(to.colour)),
        );
        let ink = if quiet { theme.ink[3] } else { theme.ink[1] };
        let volume = format!("{:.1}", link.volume);
        let volume =
            text(&painter, row.right_center() - vec2(5.0, 0.0), Align2::RIGHT_CENTER, &volume, MONO.size(9.0), ink);
        // The name has the room that the volume and the marks leave.
        let (name, at) = (to.map_or("", |to| to.name.as_str()), row.left_center() + vec2(15.0, 0.0));
        let room = (volume.left() - 16.0 - at.x).min(theme::width(&painter, name, SMALL));
        theme::text_within(&painter, at, Align2::LEFT_CENTER, name, SMALL, ink, room, 1);
        let name = Rect::from_min_size(at - vec2(0.0, 6.0), vec2(room, 12.0));
        let marks = [
            link.muted.then_some("M"),
            link.gate.map(|_| "G"),
            link.dynamics.map(|dynamics| match dynamics {
                Dynamics::Limiter { .. } => "L",
                Dynamics::Compressor { .. } => "C",
            }),
        ];
        let marks = marks.into_iter().flatten().collect::<String>();
        text(&painter, name.right_top() + vec2(2.0, 1.0), Align2::LEFT_CENTER, &marks, CAPS.size(7.0), theme.accent);

        let on = ui.interact(row, id.with(("link", link.id)), Sense::click_and_drag());
        if on.clicked() {
            actions.push(Action::Select(Selected::Link(link.id)));
        }
        if on.dragged() || on.drag_stopped() {
            let volume = link.volume - on.drag_delta().y * 0.1;
            actions.push(Action::SetLinkVolume { id: link.id, volume, done: on.drag_stopped() });
        }
        on.on_hover_text(format!(
            "Link {} to {}: {:.1} dB, pan {}{}. This changes the link only, not the fader of {}",
            name_of(doc, link.from),
            name_of(doc, link.to),
            link.volume,
            pan_name(link.pan),
            if shut { ", its gate is shut" } else { "" },
            module.name
        ));
    }
    if module.kind == OUT {
        painter.rect_filled(row(0), 4.0, theme.m[2]);
        text(&painter, row(0).left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, "Sound card", SMALL, theme.ink[1]);
    }
    y += rows as f32 * 21.0 + 22.0;

    let centre = pos2(middle, y);
    match theme::dial(ui, id.with("pan"), centre, (module.pan + 1.0) / 2.0, colour, theme, 1.0) {
        Some(Turn::To(at, done)) => {
            // The middle is easy to find again.
            let pan = if (at - 0.5).abs() < 0.02 { 0.0 } else { at * 2.0 - 1.0 };
            actions.push(Action::SetModulePan { id: module.id, pan, done });
        }
        Some(Turn::Reset) => actions.push(Action::SetModulePan { id: module.id, pan: 0.0, done: true }),
        None => {}
    }
    text(&painter, centre + vec2(0.0, 23.0), Align2::CENTER_CENTER, "PAN", CAPS.size(8.0), theme.ink[2]);
    text(
        &painter,
        centre + vec2(0.0, 35.0),
        Align2::CENTER_CENTER,
        &pan_name(module.pan),
        MONO.size(9.0),
        theme.ink[1],
    );

    // The fader, with the level of each side beside it on the same scale.
    let travel = Rect::from_min_max(pos2(rect.left(), y + 56.0), pos2(rect.right(), rect.bottom() - 92.0));
    let height_of = |place: f32| travel.bottom() - place * travel.height();
    for (_, at, label) in SCALE {
        let at = pos2(travel.left() + 30.0, height_of(at));
        text(&painter, at - vec2(6.0, 0.0), Align2::RIGHT_CENTER, label, MONO.size(8.5), theme.ink[3]);
        painter.hline(at.x - 3.0..=at.x + 1.0, at.y, Stroke::new(1.0, theme.ink[3]));
    }
    let fader = app.fader(module);
    let track = middle - 8.0;
    let stands = height_of(place(fader));
    painter.vline(track, travel.y_range(), Stroke::new(3.0, theme.lcd));
    painter.vline(track, stands..=travel.bottom(), Stroke::new(3.0, colour));
    let handle = Rect::from_center_size(pos2(track, stands), vec2(24.0, 11.0));
    theme::cap(&painter, handle, 3.0, theme);
    painter.hline(handle.x_range().shrink(4.0), stands, Stroke::new(1.5, colour));
    let grip = Rect::from_min_max(pos2(track - 14.0, travel.top() - 6.0), pos2(track + 14.0, travel.bottom() + 6.0));
    let moved = ui.interact(grip, id.with("fader"), Sense::click_and_drag());
    if moved.double_clicked() {
        actions.push(Action::SetModuleVolume { id: module.id, volume: 0.0, done: true });
    } else if moved.dragged() || moved.drag_stopped() {
        // Counted on from where the drag has got to, as a dial is. Shift is for fine work.
        let from =
            if moved.drag_started() { place(fader) } else { ui.data(|d| d.get_temp(moved.id)).unwrap_or(place(fader)) };
        let fine = if ui.input(|i| i.modifiers.shift) { 10.0 } else { 1.0 };
        // In a window so low that the fader has no travel, it stays where it is.
        let to = (from - moved.drag_delta().y / (travel.height() * fine).max(1.0)).clamp(0.0, 1.0);
        ui.data_mut(|d| d.insert_temp(moved.id, to));
        actions.push(Action::SetModuleVolume { id: module.id, volume: level_at(to), done: moved.drag_stopped() });
    }
    let meter = app.meter(module.id);
    for (side, level) in meter.sides.into_iter().enumerate() {
        let bar = Rect::from_min_max(
            pos2(middle + 14.0 + side as f32 * 10.0, travel.top()),
            pos2(middle + 21.0 + side as f32 * 10.0, travel.bottom()),
        );
        painter.rect_filled(bar, 2.0, theme.lcd);
        let top = if level < 0.001 { 0.0 } else { place(db(level)) };
        // Green up to -6 dB, yellow up to full level, red over it.
        for (from, to, colour) in
            [(0.0, place(-6.0), theme.volume), (place(-6.0), place(0.0), YELLOW), (place(0.0), 1.0, theme.rec)]
        {
            if top > from {
                let lit =
                    Rect::from_min_max(pos2(bar.left(), height_of(top.min(to))), pos2(bar.right(), height_of(from)));
                painter.rect_filled(lit, 1.0, colour);
            }
        }
    }

    let read_out = Rect::from_center_size(pos2(middle, travel.bottom() + 24.0), vec2(62.0, 20.0));
    theme::well(&painter, read_out, 4.0, theme.lcd, theme);
    let level = if fader <= SILENT { "-inf".to_string() } else { format!("{fader:.1}") };
    text(&painter, read_out.center(), Align2::CENTER_CENTER, &level, MONO.size(11.0), theme.lcd_ink);

    let flags = [("M", Flag::Mute, module.mute), ("S", Flag::Solo, module.solo), ("B", Flag::Bypass, module.bypass)];
    for (i, (letter, flag, on)) in flags.into_iter().enumerate() {
        let at = pos2(middle - 43.0 + i as f32 * 30.0, read_out.bottom() + 9.0);
        let button = Rect::from_min_size(at, vec2(26.0, 22.0));
        if theme::button(ui, id.with(letter), button, letter, on, theme).clicked() {
            actions.push(Action::Toggle(module.id, flag));
        }
    }
    let foot = pos2(rect.left() + 8.0, rect.bottom() - 13.0);
    text(&painter, foot, Align2::LEFT_CENTER, "CPU", CAPS.size(7.5), theme.ink[2]);
    let percent = format!("{:.1}%", meter.load * 100.0);
    let percent =
        text(&painter, pos2(rect.right() - 8.0, foot.y), Align2::RIGHT_CENTER, &percent, MONO.size(8.5), theme.ink[2]);
    let load = Rect::from_min_max(pos2(foot.x + 26.0, foot.y - 2.0), pos2(percent.left() - 6.0, foot.y + 2.0));
    theme::bar(&painter, load, meter.load, theme.accent, theme);

    painter.rect_stroke(rect, 8.0, Stroke::new(1.0, theme.m[5]), StrokeKind::Inside);
    if app.view.selected == this {
        painter.rect_stroke(rect.expand(1.0), 9.0, Stroke::new(2.0, theme.sel), StrokeKind::Outside);
    }
}

fn name_of(doc: &Document, module: noot_doc::Id) -> &str {
    doc.module(module).map_or("", |module| module.name.as_str())
}

/// How tall the column of meters is.
const METERS_HEIGHT: f32 = 836.0;

/// A panel of the column of meters, with its name and a note at the top. Returns what is
/// left of it under them.
fn card(ui: &Ui, theme: &Theme, at: &mut Pos2, height: f32, name: &str, note: &str) -> Rect {
    let rect = Rect::from_min_size(*at, vec2(METERS, height));
    at.y += height + 8.0;
    ui.painter().rect_filled(rect, 8.0, theme.m[0]);
    ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0, theme.m[4]), StrokeKind::Inside);
    if !name.is_empty() {
        text(ui.painter(), rect.left_top() + vec2(10.0, 14.0), Align2::LEFT_CENTER, name, CAPS, theme.ink[1]);
        text(ui.painter(), rect.right_top() + vec2(-10.0, 14.0), Align2::RIGHT_CENTER, note, SMALL, theme.ink[2]);
    }
    Rect::from_min_max(rect.left_top() + vec2(10.0, 26.0), rect.right_bottom() - vec2(10.0, 10.0))
}

fn lufs(loudness: f32) -> String {
    if loudness.is_finite() { format!("{loudness:.1}") } else { "-inf".into() }
}

/// The meters of what the sound card is sent.
fn meters(ui: &Ui, app: &App, theme: &Theme, mut at: Pos2, actions: &mut Vec<Action>) {
    let heard = app.heard();
    let painter = ui.painter();
    // A row of a card: a name, a bar and a figure.
    let reading = |line: Rect, name: &str, share: f32, colour: Color32, figure: &str| -> Rect {
        text(painter, line.left_center(), Align2::LEFT_CENTER, name, BODY.size(11.0), theme.ink[1]);
        text(painter, line.right_center(), Align2::RIGHT_CENTER, figure, MONO, theme.ink[0]);
        let bar = Rect::from_min_max(
            pos2(line.left() + 74.0, line.center().y - 2.5),
            pos2(line.right() - 62.0, line.center().y + 2.5),
        );
        theme::bar(painter, bar, share, colour, theme);
        bar
    };
    let line =
        |inner: Rect, i: usize| Rect::from_min_size(inner.min + vec2(0.0, i as f32 * 22.0), vec2(inner.width(), 20.0));

    let inner = card(ui, theme, &mut at, 156.0, "LOUDNESS", &format!("target: streaming, {TARGET:.0} LUFS"));
    let integrated = heard.integrated();
    let figure = text(
        painter,
        inner.left_top() + vec2(0.0, 14.0),
        Align2::LEFT_CENTER,
        &lufs(integrated),
        MONO.size(20.0),
        theme.ink[0],
    );
    text(
        painter,
        figure.right_center() + vec2(8.0, 2.0),
        Align2::LEFT_CENTER,
        "LUFS integrated",
        BODY.size(11.0),
        theme.ink[2],
    );
    if integrated.is_finite() {
        let verdict = match integrated - TARGET {
            off if off > 1.0 => format!("{off:.1} LU over"),
            off if off < -1.0 => format!("{:.1} LU under", -off),
            _ => "on target".into(),
        };
        text(
            painter,
            pos2(inner.right(), figure.center().y + 2.0),
            Align2::RIGHT_CENTER,
            &verdict,
            STRONG.size(11.0),
            theme.sel,
        );
    }
    let rows = [("Momentary", heard.momentary()), ("Short term", heard.short_term()), ("Integrated", integrated)];
    for (i, (name, loudness)) in rows.into_iter().enumerate() {
        // The bars run from -40 LUFS to 0, with a mark at the target.
        let share = |loudness: f32| ((loudness + 40.0) / 40.0).clamp(0.0, 1.0);
        let colour = if loudness > TARGET + 1.0 { YELLOW } else { theme.volume };
        let row = line(inner.with_min_y(inner.top() + 34.0), i);
        let bar = reading(row, name, if loudness.is_finite() { share(loudness) } else { 0.0 }, colour, &lufs(loudness));
        let mark = bar.left() + bar.width() * share(TARGET);
        painter.vline(mark, bar.y_range().expand(2.0), Stroke::new(1.5, theme.ink[0]));
    }
    let last = line(inner.with_min_y(inner.top() + 34.0), 3);
    text(painter, last.left_center(), Align2::LEFT_CENTER, "True peak", BODY.size(11.0), theme.ink[1]);
    let true_peak =
        if heard.true_peak() < 0.001 { "-inf dBTP".to_string() } else { format!("{:.1} dBTP", db(heard.true_peak())) };
    text(painter, last.left_center() + vec2(74.0, 0.0), Align2::LEFT_CENTER, &true_peak, MONO, theme.ink[0]);
    let range = format!("{:.1} LU", heard.range());
    let range = text(painter, last.right_center(), Align2::RIGHT_CENTER, &range, MONO, theme.ink[0]);
    text(painter, range.left_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, "Range", BODY.size(11.0), theme.ink[1]);

    let inner = card(ui, theme, &mut at, 196.0, "SPECTRUM", "what the sound card is sent");
    let screen = inner.with_max_y(inner.bottom() - 16.0);
    painter.rect_filled(screen, 4.0, theme.lcd);
    let each = screen.width() / BARS as f32;
    for (bar, level) in heard.spectrum().iter().enumerate() {
        let tall = ((level - FLOOR) / -FLOOR).clamp(0.0, 1.0) * (screen.height() - 4.0);
        let left = screen.left() + bar as f32 * each;
        let lit = Rect::from_min_max(
            pos2(left + 1.0, screen.bottom() - 2.0 - tall),
            pos2(left + each, screen.bottom() - 2.0),
        );
        painter.rect_filled(lit, 0.0, theme.accent);
    }
    for (hz, label) in
        [(20.0, "20"), (100.0, "100"), (500.0, "500"), (1000.0, "1k"), (5000.0, "5k"), (20_000.0, "20k Hz")]
    {
        let across = (hz / 20f32).log10() / 3.0;
        let anchor = if across > 0.9 { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
        let at = pos2(screen.left() + across * screen.width(), inner.bottom() - 6.0);
        text(painter, at, anchor, label, MONO.size(8.5), theme.ink[2]);
    }

    let correlation = heard.correlation();
    let inner = card(ui, theme, &mut at, 166.0, "STEREO / PHASE", &format!("correlation {correlation:+.2}"));
    let screen = Rect::from_min_size(inner.min, vec2(inner.height(), inner.height()));
    painter.rect_filled(screen, 4.0, theme.lcd);
    let (centre, half) = (screen.center(), screen.width() / 2.0 - 6.0);
    // Sound that is the same on both sides stands upright. Sound on one side leans to it.
    let corners = [vec2(0.0, -half), vec2(half, 0.0), vec2(0.0, half), vec2(-half, 0.0), vec2(0.0, -half)];
    painter.line(corners.iter().map(|corner| centre + *corner).collect(), Stroke::new(1.0, theme.lcd_dim));
    text(painter, screen.left_top() + vec2(10.0, 10.0), Align2::CENTER_CENTER, "L", MONO.size(8.5), theme.lcd_dim);
    text(painter, screen.right_top() + vec2(-10.0, 10.0), Align2::CENTER_CENTER, "R", MONO.size(8.5), theme.lcd_dim);
    for [left, right] in heard.stereo() {
        let dot = centre + vec2((right - left) * half / 2.0, -(left + right) * half / 2.0);
        if screen.contains(dot) {
            painter.rect_filled(Rect::from_center_size(dot, vec2(1.5, 1.5)), 0.0, theme.accent);
        }
    }
    let beside = Rect::from_min_max(pos2(screen.right() + 12.0, inner.top()), inner.max);
    let verdict = if correlation < -0.05 { "Parts are lost in mono" } else { "Mono compatible" };
    text(painter, beside.left_top() + vec2(0.0, 34.0), Align2::LEFT_CENTER, verdict, BODY.size(11.0), theme.ink[1]);
    let scale = Rect::from_min_size(beside.left_top() + vec2(0.0, 48.0), vec2(beside.width(), 5.0));
    painter.rect_filled(scale, 2.0, theme.lcd);
    painter.vline(scale.center().x, scale.y_range().expand(2.0), Stroke::new(1.0, theme.ink[2]));
    let marker = pos2(scale.left() + (correlation + 1.0) / 2.0 * scale.width(), scale.center().y);
    let colour = if correlation < -0.05 { theme.rec } else { theme.volume };
    painter.rect_filled(Rect::from_center_size(marker, vec2(5.0, 12.0)), 2.0, colour);
    for (across, label, anchor) in
        [(0.0, "-1", Align2::LEFT_CENTER), (0.5, "0", Align2::CENTER_CENTER), (1.0, "+1", Align2::RIGHT_CENTER)]
    {
        let at = pos2(scale.left() + across * scale.width(), scale.bottom() + 10.0);
        text(painter, at, anchor, label, MONO.size(8.5), theme.ink[2]);
    }
    text(painter, beside.left_top() + vec2(0.0, 92.0), Align2::LEFT_CENTER, "Width", BODY.size(11.0), theme.ink[1]);
    let width = Rect::from_min_size(beside.left_top() + vec2(0.0, 104.0), vec2(beside.width(), 5.0));
    theme::bar(painter, width, heard.width(), theme.accent, theme);

    let inner = card(ui, theme, &mut at, 110.0, "SCOPE", "20 ms");
    painter.rect_filled(inner, 4.0, theme.lcd);
    let wave = heard.scope();
    let points = (inner.width() as usize).min(wave.len());
    let curve = (0..points).map(|i| {
        let sample = wave[i * wave.len() / points].clamp(-1.0, 1.0);
        pos2(
            inner.left() + i as f32 * inner.width() / points as f32,
            inner.center().y - sample * (inner.height() / 2.0 - 3.0),
        )
    });
    painter.line(curve.collect(), Stroke::new(1.2, theme.accent));

    let inner = card(ui, theme, &mut at, 98.0, "LEVEL", "peak hold 2 s");
    let [left, right] = heard.peaks();
    for (i, (name, level)) in [("Peak L", left), ("Peak R", right), ("RMS", heard.rms())].into_iter().enumerate() {
        let colour = if i == 2 {
            theme.accent
        } else if level >= 1.0 {
            theme.rec
        } else {
            theme.volume
        };
        let share = if level < 0.001 { 0.0 } else { (db(level) + 60.0) / 60.0 };
        reading(line(inner, i), name, share, colour, &crate::decibels(level));
    }

    let inner = card(ui, theme, &mut at, 54.0, "", "");
    let row = inner.translate(vec2(0.0, -16.0));
    let clips = heard.clips();
    let lamp = if clips > 0 { theme.rec } else { theme.m[4] };
    painter.circle_filled(row.left_center() + vec2(8.0, 0.0), 7.0, lamp);
    let verdict = if clips > 0 { "Clipping" } else { "No clipping" };
    text(painter, row.left_center() + vec2(24.0, -7.0), Align2::LEFT_CENTER, verdict, STRONG, theme.ink[0]);
    let count = format!("{clips} {} since play started", if clips == 1 { "clip" } else { "clips" });
    text(painter, row.left_center() + vec2(24.0, 8.0), Align2::LEFT_CENTER, &count, SMALL, theme.ink[2]);
    let reset = Rect::from_min_size(pos2(row.right() - 52.0, row.center().y - 11.0), vec2(52.0, 22.0));
    if theme::button(ui, Id::unique("reset meters"), reset, "Reset", false, theme).clicked() {
        actions.push(Action::ResetMeters);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_of_a_fader_gives_most_of_its_room_to_the_levels_that_are_used_most() {
        assert_eq!((place(SILENT), place(0.0), place(6.0)), (0.0, 0.8, 1.0));
        assert!((place(-3.0) - 0.74).abs() < 1e-6, "half way from -6 to 0");
        assert_eq!(place(-200.0), 0.0, "below the bottom is the bottom");
    }

    #[test]
    fn a_place_on_a_fader_is_the_level_that_stands_there() {
        for level in [SILENT, -50.0, -24.0, -7.5, 0.0, 3.0, 6.0] {
            assert!((level_at(place(level)) - level).abs() < 1e-3, "{level} dB");
        }
        assert_eq!((level_at(-1.0), level_at(2.0)), (SILENT, 6.0));
    }
}
