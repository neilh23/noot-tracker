//! The control map: the controllers of the project, worked on the audio thread, so that a
//! scene fades in its own time and a move does not wait for the screen.

use crate::{LiveControl, Plan};
use noot_doc::{ControllerKind, Id, KNOB_TOP, MidiLink, MidiTarget, ParamRef, Way};
use noot_module_api::{Param, from_knob, to_knob};
use std::cell::UnsafeCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

const RESTING: u32 = 0;
const MOVING: u32 = 1;
const LANDED: u32 = 2;
const DRIVEN: u32 = 3;

/// A controller as the audio thread works it.
pub(crate) struct Control {
    pub(crate) id: Id,
    pub(crate) kind: ControllerKind,
    pub(crate) cell: Arc<ControlCell>,
}

/// Where a controller is. It outlives the plan, so that a controller on its way carries on
/// when the project changes.
pub(crate) struct ControlCell {
    state: UnsafeCell<State>,
    /// Where the audio thread has it, as the bits of two f32. For the screen.
    at: [AtomicU32; 2],
    /// `RESTING`, `MOVING`, `LANDED` until the screen has been told, or `DRIVEN` once a
    /// pattern has put it somewhere.
    phase: AtomicU32,
}

// The state is touched by the audio thread alone.
unsafe impl Send for ControlCell {}
unsafe impl Sync for ControlCell {}

struct State {
    /// Where the project had it when the audio thread last looked.
    set: [f32; 2],
    at: [f32; 2],
    /// Where it is going, and the frames it has left to get there.
    going: Option<([f32; 2], u32)>,
    /// It has been told where to go, and has yet to set out.
    setting_out: bool,
}

impl ControlCell {
    pub(crate) fn new(at: [f32; 2]) -> Self {
        Self {
            state: UnsafeCell::new(State { set: at, at, going: None, setting_out: false }),
            at: at.map(|along| AtomicU32::new(along.to_bits())),
            phase: AtomicU32::new(RESTING),
        }
    }

    fn place(&self) -> [f32; 2] {
        [0, 1].map(|axis| f32::from_bits(self.at[axis].load(Relaxed)))
    }

    /// Where the audio thread has the controller, while it is on its way.
    pub(crate) fn moving(&self) -> Option<[f32; 2]> {
        (self.phase.load(Relaxed) == MOVING).then(|| self.place())
    }

    /// Where a pattern of recorded moves has put the controller.
    pub(crate) fn driven(&self) -> Option<[f32; 2]> {
        (self.phase.load(Relaxed) == DRIVEN).then(|| self.place())
    }

    /// Where the audio thread took the controller: once for each time it has arrived.
    pub(crate) fn landed(&self) -> Option<[f32; 2]> {
        self.phase.compare_exchange(LANDED, RESTING, Relaxed, Relaxed).is_ok().then(|| self.place())
    }
}

/// A control of MIDI hardware that was learned, as the audio thread works it.
pub(crate) struct Learned {
    pub(crate) link: MidiLink,
    pub(crate) cell: Arc<LearnCell>,
}

/// What the hardware last did with a learned control, and whether it has hold of the value.
pub(crate) struct LearnCell {
    /// How far along its travel the control is, from 0 to 1, as the bits of an f32.
    knob: AtomicU32,
    /// How many times it has been moved.
    moves: AtomicU32,
    /// The control has hold of the value: it was the last to move it.
    holds: AtomicBool,
    /// The control was moved, and has yet to catch up with the value: how far along its
    /// travel it is, as the bits of an f32. `CAUGHT` where it has.
    waits: AtomicU32,
}

/// No number: the control is not waiting.
const CAUGHT: u32 = u32::MAX;
/// A control that is this near to the value has caught up with it: two of the 127 steps of
/// its travel.
const NEAR: f32 = 2.0 / 127.0;

impl LearnCell {
    /// How many times the control has been moved, and how far along its travel it is. None
    /// until it is moved.
    pub(crate) fn heard(&self) -> Option<(u32, f32)> {
        let moves = self.moves.load(Relaxed);
        (moves > 0).then(|| (moves, f32::from_bits(self.knob.load(Relaxed))))
    }

    /// Where the control is, if it was moved and has not caught up with the value yet.
    pub(crate) fn waiting(&self) -> Option<f32> {
        let waits = self.waits.load(Relaxed);
        (waits != CAUGHT).then(|| f32::from_bits(waits))
    }

    /// Something else has moved the value: the control has to catch up with it again.
    pub(crate) fn let_go(&self) {
        self.holds.store(false, Relaxed);
    }

    /// True where the control, which is now at `knob`, may move a value that is at `there`:
    /// it has hold of it, it is near it, or it has just gone past it.
    fn catches(&self, knob: f32, there: f32) -> bool {
        let past = self.waiting().is_some_and(|was| (was - there) * (knob - there) <= 0.0);
        self.holds.load(Relaxed) || (knob - there).abs() <= NEAR || past
    }
}

impl Default for LearnCell {
    fn default() -> Self {
        Self {
            knob: AtomicU32::new(0),
            moves: AtomicU32::new(0),
            holds: AtomicBool::new(false),
            waits: AtomicU32::new(CAUGHT),
        }
    }
}

/// The module that stands where a control of the hardware is, for others to be moved by.
const MIDI_CC: &str = "noot.midi_cc";

/// How far along its travel a target is that a control has to catch up with. None for one
/// that goes where the control is at once: a button, a switch, a scene, a setting with named
/// positions, one that is held in beats, which goes from one length to the next, and the
/// module that is there to follow a control.
fn stands_at(plan: &Plan, target: MidiTarget) -> Option<f32> {
    let of_setting = |target: ParamRef| {
        let node = plan.nodes.iter().find(|node| node.id == target.module)?;
        let held_in_beats = node.beats.iter().any(|held| held.param == target.param);
        let follows = node.cell.table.descriptor.id.as_str() == MIDI_CC;
        let (about, base) = slot(plan, target).filter(|_| !held_in_beats && !follows)?;
        about.labels.as_slice().is_empty().then(|| (about, unsafe { *base }))
    };
    match target {
        MidiTarget::Param(target) => of_setting(target).map(|(about, value)| to_knob(about, value)),
        MidiTarget::Controller { id, axis } => {
            let control = find(plan, id)?;
            match &control.kind {
                // Its setting may have been moved in another way since it was.
                ControllerKind::Knob(way) | ControllerKind::Slider(way) => {
                    of_setting(way.target).map(|(about, value)| along(way, about, value))
                }
                ControllerKind::CrossFader { .. } | ControllerKind::Viewport { .. } => {
                    Some(unsafe { &*control.cell.state.get() }.at[axis.min(1)])
                }
                _ => None,
            }
        }
    }
}

/// Where a control of hardware that is `knob` of the way along its travel puts a controller:
/// a switch has a position for each equal part of the travel.
pub fn hardware_place(kind: &ControllerKind, knob: f32) -> f32 {
    match kind {
        ControllerKind::Switch { positions, .. } => (knob * positions.len().saturating_sub(1) as f32).round(),
        _ => knob,
    }
}

/// A control of MIDI hardware was moved. What was learned for it goes where the control is,
/// at once: a controller as if a hand had put it there, a setting along the travel of its
/// knob. A scene is gone to when the control passes the middle of its travel. With
/// `soft_takeover`, a control that is not where the value is moves nothing until it has
/// caught up with it.
pub(crate) fn hear(plan: &Plan, moved: LiveControl, soft_takeover: bool, rate: f64) {
    let knob = moved.value as f32 / 127.0;
    let learned = |learned: &&Learned| (learned.link.channel, learned.link.control) == (moved.channel, moved.number);
    for learned in plan.learned.iter().filter(learned) {
        let there = stands_at(plan, learned.link.target).filter(|_| soft_takeover);
        if there.is_some_and(|there| !learned.cell.catches(knob, there)) {
            learned.cell.waits.store(knob.to_bits(), Relaxed);
            continue;
        }
        learned.cell.waits.store(CAUGHT, Relaxed);
        learned.cell.holds.store(true, Relaxed);
        match learned.link.target {
            MidiTarget::Controller { id, axis } => match find(plan, id) {
                Some(Control { kind: ControllerKind::Scene { .. }, .. }) if knob >= 0.5 => {
                    start(plan, id, [0.0; 2], 0, rate);
                }
                Some(control) => {
                    let state = unsafe { &mut *control.cell.state.get() };
                    state.at[axis.min(1)] = hardware_place(&control.kind, knob);
                    (state.going, state.setting_out) = (None, false);
                    put(plan, control, state.at);
                    control.cell.phase.store(RESTING, Relaxed);
                }
                None => {}
            },
            MidiTarget::Param(target) => {
                if let Some((about, base)) = slot(plan, target) {
                    let value = from_knob(about, knob);
                    unsafe { *base = if about.labels.as_slice().is_empty() { value } else { value.round() } };
                }
            }
        }
        learned.cell.knob.store(knob.to_bits(), Relaxed);
        learned.cell.moves.fetch_add(1, Relaxed);
    }
}

/// How far along its way a setting that has this value is, from 0 to 1.
pub fn along(way: &Way, about: &Param, value: f32) -> f32 {
    let (from, to) = (to_knob(about, way.from), to_knob(about, way.to));
    if from == to {
        return 0.0;
    }
    way.curve.unshape(((to_knob(about, value) - from) / (to - from)).clamp(0.0, 1.0))
}

/// Works out what a controller sets when it stands at `at`, and calls `set` for each
/// setting. A setting goes along the travel of its own knob, so a frequency moves by ratio.
/// A value is kept inside what the setting can be, and a setting with named positions is
/// given a whole one.
pub fn controller_sets<'a>(
    kind: &ControllerKind,
    at: [f32; 2],
    about: impl Fn(ParamRef) -> Option<&'a Param>,
    mut set: impl FnMut(ParamRef, f32),
) {
    let mut give = |target: ParamRef, about: &Param, value: f32| {
        let value = if about.labels.as_slice().is_empty() { value } else { value.round() };
        set(target, value.clamp(about.min, about.max));
    };
    let on_the_way = |way: &Way, at: f32| {
        let about = about(way.target)?;
        let (from, to) = (to_knob(about, way.from), to_knob(about, way.to));
        Some((about, from_knob(about, from + (to - from) * way.curve.shape(at))))
    };
    match kind {
        ControllerKind::Knob(way) | ControllerKind::Slider(way) => {
            if let Some((about, value)) = on_the_way(way, at[0]) {
                give(way.target, about, value);
            }
        }
        ControllerKind::Button { way, .. } => {
            if let Some((about, value)) = on_the_way(way, at[0].round()) {
                give(way.target, about, value);
            }
        }
        // The first setting is at the far end of its way when the fader is at the left.
        ControllerKind::CrossFader { ends, .. } => {
            for (end, at) in ends.iter().zip([1.0 - at[0], at[0]]) {
                if let Some(way) = end
                    && let Some((about, value)) = on_the_way(way, at)
                {
                    give(way.target, about, value);
                }
            }
        }
        ControllerKind::Viewport { sets, curves, .. } => {
            let (across, down) = (curves[0].shape(at[0]), curves[1].shape(at[1]));
            for corners in sets {
                let Some(about) = about(corners.target) else { continue };
                let [top_left, top_right, bottom_left, bottom_right] = corners.values.map(|v| to_knob(about, v));
                let top = top_left + (top_right - top_left) * across;
                let bottom = bottom_left + (bottom_right - bottom_left) * across;
                give(corners.target, about, from_knob(about, top + (bottom - top) * down));
            }
        }
        ControllerKind::Switch { positions, .. } => {
            for (target, value) in positions.get(at[0] as usize).into_iter().flat_map(|position| &position.sets) {
                if let Some(about) = about(*target) {
                    give(*target, about, *value);
                }
            }
        }
        _ => {}
    }
}

fn find(plan: &Plan, id: Id) -> Option<&Control> {
    plan.controls.iter().find(|control| control.id == id)
}

/// A setting as the plan has it: what is known about it, and the base value of its slot.
fn slot(plan: &Plan, target: ParamRef) -> Option<(&'static Param, *mut f32)> {
    let cell = &plan.nodes.iter().find(|node| node.id == target.module)?.cell;
    let table = cell.table;
    let about = table.descriptor.params.as_slice().get(target.param)?;
    Some((about, unsafe { &raw mut (*cell.slots.get()).base[target.param] }))
}

/// Starts a controller on its way to a place, to be there in `frames`. A scene starts every
/// controller it has a place for, to be there when the time of the scene is up.
pub(crate) fn start(plan: &Plan, id: Id, to: [f32; 2], frames: u32, rate: f64) {
    let Some(control) = find(plan, id) else { return };
    let ControllerKind::Scene { places, fade } = &control.kind else { return go(control, to, frames) };
    let frames = (*fade as f64 * rate) as u32;
    for (id, to) in places {
        if let Some(control) = find(plan, *id) {
            go(control, *to, frames);
        }
    }
}

fn go(control: &Control, to: [f32; 2], frames: u32) {
    if !control.kind.has_a_place() {
        return;
    }
    let state = unsafe { &mut *control.cell.state.get() };
    (state.going, state.setting_out) = (Some((to, frames)), true);
    control.cell.phase.store(MOVING, Relaxed);
}

/// The user has taken hold of a controller and put it somewhere. It is on its way nowhere
/// and no pattern has it, and what it sets is as the hand has it, whether or not the
/// project says anything new.
pub(crate) fn take(plan: &Plan, id: Id, at: [f32; 2]) {
    let Some(control) = find(plan, id) else { return };
    let state = unsafe { &mut *control.cell.state.get() };
    (state.at, state.going) = (at, None);
    put(plan, control, at);
    control.cell.phase.store(RESTING, Relaxed);
}

/// Takes each controller that is on its way a chunk further, and writes what it sets there
/// into the slots.
pub(crate) fn step(plan: &Plan, frames: usize) {
    for control in plan.controls.iter() {
        let state = unsafe { &mut *control.cell.state.get() };
        // A place that has changed in the project is the user's doing.
        if let Some(set) = control.kind.place()
            && set.map(f32::to_bits) != state.set.map(f32::to_bits)
        {
            (state.set, state.at) = (set, set);
            let _ = control.cell.phase.compare_exchange(DRIVEN, RESTING, Relaxed, Relaxed);
        }
        let Some((to, left)) = state.going else { continue };
        // These keep no place of their own: they set out from where their setting is now,
        // after what the project has changed in this chunk.
        if std::mem::take(&mut state.setting_out)
            && let ControllerKind::Knob(way) | ControllerKind::Slider(way) | ControllerKind::Button { way, .. } =
                &control.kind
            && let Some((about, base)) = slot(plan, way.target)
        {
            state.at = [along(way, about, unsafe { *base }), 0.0];
        }
        // A switch and a button never rest in between.
        let jumps = matches!(control.kind, ControllerKind::Switch { .. } | ControllerKind::Button { .. });
        if jumps || left as usize <= frames {
            (state.at, state.going) = (to, None);
        } else {
            let share = frames as f32 / left as f32;
            state.at = [0, 1].map(|axis| state.at[axis] + (to[axis] - state.at[axis]) * share);
            state.going = Some((to, left - frames as u32));
        }
        put(plan, control, state.at);
        if state.going.is_none() {
            control.cell.phase.store(LANDED, Relaxed);
        }
    }
}

/// Writes what a controller sets where it stands into the slots, and tells the screen where
/// that is.
fn put(plan: &Plan, control: &Control, at: [f32; 2]) {
    let about = |target| slot(plan, target).map(|(about, _)| about);
    controller_sets(&control.kind, at, about, |target, value| {
        if let Some((_, base)) = slot(plan, target) {
            unsafe { *base = value };
        }
    });
    for (shown, at) in control.cell.at.iter().zip(at) {
        shown.store(at.to_bits(), Relaxed);
    }
}

/// A cell of a pattern puts a controller somewhere, at once. `knob` is a place along its
/// travel from 0 to 1: for a switch, the number of a position over `KNOB_TOP`. `axis` 1 is
/// the way down of a viewport.
pub(crate) fn drive(plan: &Plan, id: Id, axis: usize, knob: f32) {
    let Some(control) = find(plan, id) else { return };
    let state = unsafe { &mut *control.cell.state.get() };
    state.at[axis.min(1)] = match control.kind {
        ControllerKind::Switch { .. } => (knob * KNOB_TOP as f32).round(),
        _ => knob,
    };
    (state.going, state.setting_out) = (None, false);
    put(plan, control, state.at);
    control.cell.phase.store(DRIVEN, Relaxed);
}
