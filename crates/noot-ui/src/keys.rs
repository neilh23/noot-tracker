//! From key presses to the commands of `noot-app`.

use egui::{Event, Key, Modifiers, Ui};
use noot_app::{Action, App, COMMANDS, Tab};

/// The two rows of note keys of a tracker: Z S X D C ... is one octave, Q 2 W 3 E ... the next.
/// A key's place in the list is how many semitones it is above the Z key.
pub const NOTE_KEYS: [Key; 25] = {
    use Key::*;
    [Z, S, X, D, C, V, G, B, H, N, J, M, Q, Num2, W, Num3, E, R, Num5, T, Num6, Y, Num7, U, I]
};

pub fn note_key(key: Key) -> Option<u32> {
    // The comma is the C above the bottom row, as the Q key is.
    let key = if key == Key::Comma { Key::Q } else { key };
    NOTE_KEYS.iter().position(|k| *k == key).map(|i| i as u32)
}

fn name(key: Key) -> &'static str {
    match key {
        Key::OpenBracket => "[",
        Key::CloseBracket => "]",
        Key::Minus => "-",
        // The key with = and + on it, and the + of the number pad.
        Key::Equals | Key::Plus => "=",
        Key::Period => ".",
        other => other.name(),
    }
}

/// A key as the command list writes it: "Ctrl+Shift+Z".
pub(crate) fn combo(modifiers: Modifiers, key: Key) -> String {
    // On most keyboards a + is typed with Shift: that Shift is no part of the key.
    let shift = modifiers.shift && key != Key::Plus;
    let held = [(modifiers.command || modifiers.ctrl, "Ctrl+"), (shift, "Shift+"), (modifiers.alt, "Alt+")];
    held.iter().filter(|(down, _)| *down).map(|(_, name)| *name).chain([name(key)]).collect()
}

/// True for the key that a command has, whatever is held with it: for a command that goes on
/// for as long as its key is down.
fn is_key_of(app: &App, action: Action, key: Key) -> bool {
    let command = COMMANDS.iter().find(|command| command.action == action);
    command.is_some_and(|command| app.key_of(command).rsplit('+').next() == Some(name(key)))
}

/// A key that is held down is sent again and again. That is wanted of a key that moves
/// something, takes something away or undoes, and of the key that types a note off. The
/// command of any other key runs once for a press: a switch must not flip for as long as its
/// key is held.
fn goes_on(key: Key) -> bool {
    use Key::*;
    let moves = matches!(key, ArrowUp | ArrowDown | ArrowLeft | ArrowRight | PageUp | PageDown | Home | End | Tab);
    moves || matches!(key, Backspace | Delete | Insert | Period | OpenBracket | CloseBracket | Z | Num1)
}

/// Runs the commands for the keys pressed since the last frame.
pub fn handle(ui: &Ui, app: &mut App) {
    // A window that is left while a key is held is not told when the key goes up.
    if app.nudging() != 0 && !ui.input(|i| i.focused) {
        app.run(Action::NudgeTempo(0));
    }
    for event in ui.input(|i| i.events.clone()) {
        match event {
            // The toolkit turns these three keys into events of their own.
            Event::Copy => drop(app.key("Ctrl+C")),
            Event::Cut => drop(app.key("Ctrl+X")),
            Event::Paste(_) => drop(app.key("Ctrl+V")),
            // Fill is held for as long as its key is.
            Event::Key { key, pressed: false, .. } if app.fill() && is_key_of(app, Action::SetFill(true), key) => {
                app.run(Action::SetFill(false));
            }
            // So is a nudge of the tempo.
            Event::Key { key, pressed: false, .. }
                if app.nudging() != 0 && is_key_of(app, Action::NudgeTempo(app.nudging()), key) =>
            {
                app.run(Action::NudgeTempo(0));
            }
            Event::Key { key, physical_key, pressed: true, repeat, modifiers } => {
                // Where a key is on the keyboard, for note keys and for keys like Shift+1
                // that type something else on some keyboards.
                let place = physical_key.unwrap_or(key);
                let keys = [combo(modifiers, key), combo(modifiers, place)];
                let has_a_command = app.commands().any(|command| keys.iter().any(|key| app.key_of(command) == key));
                if repeat && has_a_command && !goes_on(key) && !goes_on(place) {
                    // The command ran when the key went down.
                } else if key == Key::Escape && app.view.effects {
                    app.run(Action::ShowEffects(false));
                } else if key == Key::Escape {
                    // Esc shuts the list of modules, and then goes back from performance mode
                    // or from full-screen editing.
                    let leave = app.view.full_screen && !app.view.adding;
                    app.run(match (app.view.performing && !app.view.adding, leave) {
                        (true, _) => Action::TogglePerformance,
                        (false, true) => Action::ToggleFullScreen,
                        (false, false) => Action::ShowAdd(false),
                    });
                } else if app.key(&keys[0]) || app.key(&keys[1]) {
                } else if app.recording_notes() {
                    // What is played goes where the music is: nothing is typed at the cursor.
                } else if app.view.tab == Tab::Pattern && !modifiers.command && !modifiers.ctrl && !modifiers.alt {
                    match (app.view.cursor.part, note_key(place)) {
                        (0, Some(note)) if !repeat && !modifiers.shift => app.run(Action::EnterNote(note)),
                        (0, _) => {}
                        _ => {
                            if let [typed] = name(key).as_bytes() {
                                app.run(Action::Type(*typed as char));
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}
