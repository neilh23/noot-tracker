# App core 1 review (helper report, condensed)
A1 lib.rs:2457 `Discard` sets saved = changes before the wrapped action succeeded: Open of an unreadable file after "lose them" leaves old project open and marked saved; Quit then deletes autosave. Fix: remember (saved, session) before run(*action); if session unchanged and !quit, put saved back. HIGH CONFIRMED
A2 pattern.rs:575 (also 798, 817, 398) pattern with 0 tracks and 0 columns (moves pattern of a view whose controllers were all deleted) indexed at columns[0]: typing a hex digit, Delete, Ctrl+C panic; Ctrl+A underflow. Fix: early return when tracks.len() + columns.len() == 0 (or column_at_cursor None when column missing). HIGH CONFIRMED
A3 history.rs:111 samples_of counts only SampleRef.hash, not .original: "Save a copy" and "Drop history" lose the sound that "Reset sample" needs. Fix: yield sample.original too when not empty (samples_of, samples_of_step). medium CONFIRMED
A4 song.rs:245 copied block does not get `restart` of its source. Fix: copy restart too. medium CONFIRMED
A5 pattern.rs:1010 Stretch writes empty cells over rows below the selection (note on row 3 lost when rows 0..=1 stretched), status silent. Fix: keep cells below where no stretched cell lands, or count as lost. medium CONFIRMED
A6 noot-doc edit.rs:1057 (from variations.rs:82) number of a deleted variation stays in block orders and is reused by the next new variation. Fix: on removal set order entries naming it to 1. medium CONFIRMED
A7 files.rs:340 "Not now" keeps the autosaved copy only until next quit (lib.rs:2486 removes) or next autosave. Fix: label says what it does, or move declined copy aside. medium CONFIRMED
A8 files.rs:223 save_settings unwraps JSON: non-UTF-8 path in recent panics. Fix: report error instead of unwrap. medium PLAUSIBLE
A9 variations.rs:84, pattern.rs:233 editor changes pattern although the edit was refused (stage lock/frozen). Fix: show_pattern only when edit returned true. low CONFIRMED
A10 files.rs:848 (830, 764) with_extension cuts typed name at last dot: "Song v1.2 final" -> "Song v1.noot". Fix: append ending as ExportMidi does at :799. low CONFIRMED
A11 pattern.rs:957 (964, 974) Fill with cursor in chance/condition column fills fine tune. low CONFIRMED
A12 pattern.rs:402, 893 note can be typed above 127 (octave 8 + top key = 132); transpose clamps to 127 and loses intervals. low
Improvements: J1 files.rs:540/550 autosave serialises whole doc+history on UI thread each minute: do to_value in the job. J2 files.rs:532 autosaved set before write known to work. J3 files.rs:634 stale side file after save/discard -> "was not closed properly". J4 keys.rs:126 key clash checked only within same place. J5 follow.rs:153 status set after edit whether or not done.
