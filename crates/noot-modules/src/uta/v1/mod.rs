//! UtaNoot: sings the lines of words in its slots with a recorded voice, from a voice bank
//! made for the UTAU program. The program reads the words for the bank and hands them over
//! as notes, each with the pieces of the bank it is sung with (`piece`). A piece is sung as
//! it was recorded up to its held part, and that is made as long as the note needs, at the
//! pitch of the note (`noot_dsp::sing`). Each piece is faded into the one before it.
//!
//! It is played as VocalNoot is: what the notes and the effects of a pattern do is the same
//! code (`choir`).

use crate::choir::{A_BREATH, Choir, Common, Ending, Played, Sings, Sway, Words};
pub use crate::choir::{BREATHE, SLIDE, SLOTS, SYLLABLE, VOICES, WORDS};
use crate::vocal;
use noot_dsp::sing::{Singing, Want};
use noot_dsp::voice::BREATH_IN;
use noot_dsp::{approach, db_to_gain};
use noot_module_api::*;
use std::f32::consts::TAU;

pub const PLAYED: usize = 0;
pub const ROOT: usize = 1;
pub const FIRST_KEY: usize = 2;
pub const STEP: usize = 3;
pub const SIZE: usize = 4;
pub const VIBRATO: usize = 5;
pub const VIBRATO_SPEED: usize = 6;
pub const DRIFT: usize = 7;
pub const GLIDE: usize = 8;
pub const RELEASE: usize = 9;
pub const CONSONANTS: usize = 10;
pub const SINGERS: usize = 11;
pub const VOLUME: usize = 12;
pub const AFTER: usize = 13;
pub const BREATHS: usize = 14;
pub const VOICE: usize = 15;
pub const LANGUAGE: usize = 16;

pub const PITCHED: f32 = 0.0;
pub const FIXED: f32 = 1.0;
const PLAYEDS: [Str; 2] = [Str::new("pitched"), Str::new("fixed")];
pub const AGAIN: f32 = 0.0;
pub const STOP: f32 = 1.0;
const AFTERS: [Str; 2] = [Str::new("start again"), Str::new("stop")];
/// The most voices of a bank that the switch chooses between.
pub const BANK_VOICES: usize = 4;
const LANGUAGES: [Str; 3] = [Str::new("of the bank"), Str::new("English"), Str::new("Japanese")];
const BANK_VOICE: [Str; BANK_VOICES] = [Str::new("first"), Str::new("second"), Str::new("third"), Str::new("fourth")];

/// A held sound is never shorter than this, however much there is to fit in after it.
const SHORTEST_VOWEL_MS: f32 = 30.0;
/// A piece takes at least this long to fade into the one before it.
const SHORTEST_FADE_MS: f32 = 5.0;
/// How long a held sound takes to fade out where a silence follows it.
const INTO_SILENCE_MS: f32 = 30.0;
/// This much of each end of a held part is left out when it is gone through again and again,
/// and a held part that is shorter than this is not gone through.
const EDGE_MS: f64 = 5.0;
const SHORTEST_HELD_MS: f64 = 20.0;
/// How fast a held part is gone through, next to how fast it was sung.
const HELD_SPEED: f64 = 0.5;
/// A turn of a wave is never longer than this, in seconds: a longer way from one to the next
/// is a stretch with no pitch. And it is never shorter than the other: turns that are found
/// closer together are in a hiss, which has no pitch.
const LONGEST_TURN: f64 = 0.025;
const SHORTEST_TURN: f64 = 1.0 / 800.0;
const ATTACK_MS: f32 = 12.0;
/// How long a line takes to stop after its last sound, if that is not a held one.
const CONSONANT_ENDS_MS: f32 = 30.0;
const CUT_MS: f32 = 6.0;
const PAN_MS: f32 = 20.0;
/// The pitch is worked out once in this many frames.
const SLOW: u32 = 8;
/// The consonants are as loud as they were recorded with the setting here.
const CONSONANTS_AS_RECORDED: f32 = 0.8;
/// A recorded breath is as loud as it was recorded with the breaths at this.
const BREATHS_AS_RECORDED: f32 = 0.5;
/// One voice at full volume is this loud, next to how loud it was recorded.
const LEVEL: f32 = 0.5;

/// What a slot sings where no line was read for it: nothing.
const NOTHING: [f64; sung::FIELDS] = {
    let mut note = [0.0; sung::FIELDS];
    note[sung::FROM] = sung::AT_THE_ROOT;
    note[sung::TO] = sung::AT_THE_ROOT;
    note
};

/// The numbers of the pieces a note is sung with.
fn pieces(note: &[f64]) -> &[f64] {
    &note[sung::FIRST..sung::FIRST + (note[sung::SOUNDS].max(0.0) as usize).min(sung::MOST)]
}

/// The bank, as the module is handed it for a chunk.
#[derive(Clone, Copy)]
struct Bank<'a> {
    sample: Option<Sample<'a>>,
    pieces: Pieces<'a>,
    /// How many frames of the sample go by in a frame.
    own: f64,
}

impl<'a> Bank<'a> {
    /// The piece with a number, as it was recorded for a note: where a piece was recorded for
    /// several notes, the one that is for this note.
    fn piece(&self, number: f64, key: f32) -> Option<&'a [f64]> {
        let first = self.pieces.piece(number as usize)?;
        let same = (0..=first[piece::MORE] as usize).filter_map(|more| self.pieces.piece(number as usize + more));
        let key = key.round() as f64;
        same.clone().find(|piece| (piece[piece::KEY_LOW]..=piece[piece::KEY_HIGH]).contains(&key)).or(Some(first))
    }

    /// How many frames a part of a piece lasts when it is sung as it was recorded.
    fn frames(&self, piece: &[f64], from: usize, to: usize) -> f32 {
        ((piece[to] - piece[from]) / self.own) as f32
    }

    /// How long the start of a piece lasts, up to the frame of it that is due at a time. It
    /// joins the piece to the sound before it, and is sung over the end of that.
    fn lead(&self, piece: &[f64]) -> f32 {
        self.frames(piece, piece::START, piece::ON_THE_NOTE).max(0.0)
    }

    /// How long the leads of the pieces with these numbers last together.
    fn leads(&self, numbers: &[f64], key: f32) -> f32 {
        numbers.iter().filter_map(|number| self.piece(*number, key)).map(|piece| self.lead(piece)).sum()
    }

    /// How long before a note the first of its pieces starts. Each piece starts where the
    /// one before it is due, and the held one is due on the note.
    fn before(&self, note: Option<&[f64]>, key: f32) -> f32 {
        let Some(note) = note else { return 0.0 };
        let (all, held) = (pieces(note), note[sung::VOWEL] as usize);
        self.leads(&all[..(held + 1).min(all.len())], key)
    }
}

/// What the settings come to for a stretch of frames.
struct Settings {
    rate: f32,
    pitched: bool,
    root: f32,
    /// How many frames a step of the lines lasts.
    step: f32,
    vibrato: f32,
    vibrato_hz: f32,
    drift: f32,
    /// How many times smaller the throat is.
    smaller: f64,
    /// How loud the parts with no pitch are, next to how they were recorded, and the breaths.
    consonants: f32,
    breaths: f32,
    // How far each thing that glides moves in a frame, or in `SLOW` frames.
    glide: f32,
    /// How many frames before a note is due the pitch starts to go to it.
    glide_ahead: f32,
    attack: f32,
    release: f32,
    consonant_ends: f32,
    cut: f32,
    pan: f32,
    /// For a breath that is made, as VocalNoot makes it, where the bank has none.
    made: vocal::Settings,
}

impl Settings {
    fn new(params: &[f32], rate: f32) -> Self {
        Self {
            rate,
            pitched: params[PLAYED].round() == PITCHED,
            root: params[ROOT].round(),
            step: params[STEP] * 0.001 * rate,
            vibrato: params[VIBRATO],
            vibrato_hz: params[VIBRATO_SPEED],
            drift: params[DRIFT],
            smaller: 2f64.powf((0.5 - params[SIZE] as f64) * 1.3),
            consonants: params[CONSONANTS] / CONSONANTS_AS_RECORDED,
            breaths: params[BREATHS],
            glide: approach(params[GLIDE], rate / SLOW as f32),
            glide_ahead: params[GLIDE] * 0.001 * rate,
            attack: approach(ATTACK_MS, rate),
            release: approach(params[RELEASE], rate),
            consonant_ends: approach(CONSONANT_ENDS_MS, rate),
            cut: approach(CUT_MS, rate),
            pan: approach(PAN_MS, rate),
            made: vocal::settings_for_a_breath(params[SIZE], params[BREATHS], rate),
        }
    }

    fn frames(&self, ms: f32) -> f32 {
        ms * 0.001 * self.rate
    }
}

/// How many frames of the sample earlier the turns of the wave around `new` have to come than
/// those around `old`, for the two waves to fall together: the wave at the turn of `new`,
/// moved by so much, is then most like the wave at the turn of `old`. None where one of the
/// two has no pitch.
fn in_step(sample: Sample, marks: &[f64], old: f64, new: f64) -> Option<f64> {
    let turn = turn_at(marks, old, sample.rate)?.min(turn_at(marks, new, sample.rate)?);
    let mark = |at: f64| {
        let next = marks.partition_point(|mark| *mark <= at);
        let near = [next.checked_sub(1), Some(next)].into_iter().flatten().filter_map(|n| marks.get(n));
        near.min_by(|a, b| (*a - at).abs().total_cmp(&(*b - at).abs())).copied()
    };
    let (old, new) = (mark(old)?, mark(new)?);
    let data = sample.channel(0);
    let wave = |frame: f64| if frame < 0.0 { 0.0 } else { data.get(frame as usize).copied().unwrap_or(0.0) };
    // One turn of each is looked at, at 128 places at the most.
    let stride = (turn / 128.0).max(1.0);
    let places = (turn / stride) as usize;
    let place = |n: usize| (n as f64 - places as f64 / 2.0) * stride;
    let alike = |moved: f64| (0..places).map(|n| wave(old + place(n)) * wave(new + moved + place(n))).sum::<f32>();
    (0..places).map(place).max_by(|a, b| alike(*a).total_cmp(&alike(*b)))
}

/// A piece that is sounding.
#[derive(Clone, Copy)]
struct Deck {
    singing: Singing,
    /// Where its held part starts in the sample, and where the piece ends.
    held_from: f64,
    end: f64,
    /// Where it is in the sample, and whether it is going back through its held part.
    at: f64,
    back: bool,
    /// It goes through its held part again and again until it is faded out. If not, it
    /// stops at its end.
    holds: bool,
    /// How loud it is, from 0 to 1, where that is going, and how far it moves in a frame.
    level: f32,
    to: f32,
    moves: f32,
    /// It is a breath: as loud as the breaths are, and sung as it was recorded.
    breath: bool,
    /// How many times higher it is sung than it was recorded, where it has a pitch, and
    /// whether that has been looked up yet.
    higher: Option<f64>,
    looked: bool,
}

/// How long the turn of the wave is that a place of the sample is in, in frames of the sample,
/// if there is a pitch there.
fn turn_at(marks: &[f64], at: f64, rate: f64) -> Option<f64> {
    let next = marks.partition_point(|mark| *mark <= at);
    let voiced = |turn: &f64| (SHORTEST_TURN * rate..LONGEST_TURN * rate).contains(turn);
    let turn = |from: usize| Some(marks.get(from + 1)? - marks.get(from)?).filter(voiced);
    // The turn it is in. Just outside a stretch with a pitch, it is the turn at the edge of
    // that, if the place is no further from it than the turn is long.
    let inside = next.checked_sub(1).and_then(turn);
    let after = || turn(next).filter(|turn| marks[next] - at < *turn);
    let before = || next.checked_sub(2).and_then(turn).filter(|turn| at - marks[next - 1] < *turn);
    inside.or_else(after).or_else(before)
}

impl Deck {
    fn off() -> Self {
        Self {
            singing: Singing::default(),
            held_from: 0.0,
            end: 0.0,
            at: 0.0,
            back: false,
            holds: false,
            level: 0.0,
            to: 0.0,
            moves: 0.0,
            breath: false,
            higher: None,
            looked: false,
        }
    }

    fn sounds(&self) -> bool {
        self.level > 0.0 || self.to > 0.0
    }

    /// Fades it out over this many frames.
    fn fade_out(&mut self, frames: f32) {
        let moves = 1.0 / frames.max(1.0);
        // One that is fading out already does not slow down.
        self.moves = if self.to == 0.0 { self.moves.max(moves) } else { moves };
        self.to = 0.0;
    }

    /// The next frame of it, sung at a pitch. `look`: the pitch it was recorded at is looked
    /// up again here.
    fn next(&mut self, bank: &Bank, hz: f32, set: &Settings, look: bool) -> f32 {
        let Some(sample) = bank.sample else { return 0.0 };
        self.level += (self.to - self.level).clamp(-self.moves, self.moves);
        let marks = bank.pieces.marks;
        if look || !self.looked {
            // The turn of the wave that it is in, if there is one, says how high it was sung.
            let turn = turn_at(marks, self.at, sample.rate).filter(|_| !self.breath);
            self.higher = turn.map(|turn| (hz as f64 * turn / sample.rate).clamp(0.25, 4.0));
            self.looked = true;
        }
        let data = sample.channel(0);
        let sound =
            |frame: i64| [usize::try_from(frame).ok().and_then(|frame| data.get(frame)).copied().unwrap_or(0.0), 0.0];
        let loud = match (self.breath, self.higher) {
            (true, _) => set.breaths / BREATHS_AS_RECORDED,
            (false, None) => set.consonants,
            (false, Some(_)) => 1.0,
        };
        // Its held part is gone through slowly, forwards and back.
        let (edge, shortest) = (EDGE_MS * 0.001 * sample.rate, SHORTEST_HELD_MS * 0.001 * sample.rate);
        let (low, high) = (self.held_from + edge, self.end - edge);
        let held = self.holds && self.at >= low && high - low >= shortest;
        let speed = bank.own * if held { HELD_SPEED } else { 1.0 };
        let want = Want { at: self.at, speed, own: bank.own, higher: self.higher, smaller: set.smaller, level: loud };
        // Its own level is not handed on with the rest: a turn of the voice is as loud to its
        // end as it was at its start, and a fade can be shorter than a turn.
        let out = self.level * self.singing.next(sound, marks, set.rate as f64, &want)[0];
        if self.back {
            self.at -= speed;
            self.back = self.at > low;
        } else if self.at + speed < high {
            self.at += speed;
        } else if held {
            self.back = true;
        } else if !self.holds || self.higher.is_none() {
            // It is at its end, or it cannot be held there: a sound with no pitch that stood
            // still would ring.
            self.fade_out(set.frames(SHORTEST_FADE_MS));
            self.at = (self.at + speed).min(self.end);
        }
        out
    }
}

/// One voice: it sings one line.
#[derive(Clone, Copy)]
struct Singer {
    c: Common,
    /// Which piece of its note it is on, and how many frames of that are left.
    piece: usize,
    left: f32,
    /// In a silence: how many frames at the end of it the breath in takes.
    breath: f32,
    /// The piece it is on is the one that is held for the note.
    on_held: bool,
    /// How many frames it has sung this part of the line for, and when on that clock the
    /// held piece of the note it is singing lands on the note.
    clock: f64,
    due: f64,
    loud: f32,
    /// The piece that came last, and the one before it, which fades out.
    decks: [Deck; 2],
    newest: usize,
    /// Whether it has a pitch yet, and the pitch it sings now, in Hz.
    tuned: bool,
    hz: f32,
    /// The pitch that the note before this one ended at, if it is sung straight on from it:
    /// the pitch stays there until this note is due.
    was_at: Option<f32>,
    /// When, on its clock, the held sound of its note ends and what comes after it is due.
    /// Not known while the sound is held for a key.
    vowel_ends: f64,
    /// How much later than its step the note it is on is due: the first note of a line, whose
    /// pieces cannot start before the key is pressed. The notes after it are on their steps.
    late: f64,
    sway: Sway,
    frame: u32,
    /// The breath it makes where the bank has none, and the frame of the stretch that is
    /// being sung at which that starts.
    made: vocal::Singer,
    made_from: usize,
}

impl Sings for Singer {
    fn free() -> Self {
        Self {
            c: Common::free(),
            piece: 0,
            left: 0.0,
            breath: 0.0,
            on_held: false,
            clock: 0.0,
            due: 0.0,
            loud: 0.0,
            decks: [Deck::off(); 2],
            newest: 0,
            tuned: false,
            hz: 0.0,
            was_at: None,
            vowel_ends: 0.0,
            late: 0.0,
            sway: Sway::default(),
            frame: 0,
            made: <vocal::Singer as Sings>::free(),
            made_from: 0,
        }
    }

    fn common(&self) -> &Common {
        &self.c
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.c
    }
}

impl Singer {
    /// The pitch that a note of the line starts at, as the number of a note: the recording of
    /// a piece that is for this pitch is the one that is sung.
    fn key(&self, note: &[f64], set: &Settings) -> f32 {
        if self.c.only {
            return self.c.step as f32;
        }
        let written = if note[sung::FROM] < 0.0 { set.root } else { note[sung::FROM] as f32 };
        if set.pitched { self.c.step as f32 + written - set.root } else { written }
    }

    /// Starts a piece at a frame of the sample. It fades in over `fade` frames, as what was
    /// sounding fades out.
    fn sound(&mut self, piece: &[f64], from: f64, holds: bool, fade: f32, set: &Settings, bank: &Bank) {
        let fade = fade.max(set.frames(SHORTEST_FADE_MS));
        let before = &mut self.decks[self.newest];
        before.fade_out(fade);
        // A sound with a pitch that comes in over another is put in step with it. If not, the
        // two can cancel each other for as long as the fade lasts.
        let earlier = bank.sample.filter(|_| before.sounds() && before.higher.is_some() && self.hz > 0.0);
        let earlier = earlier.and_then(|sample| in_step(sample, bank.pieces.marks, before.at, from));
        let singing = match earlier {
            Some(earlier) => before.singing.in_step(earlier / (bank.own * set.smaller), (set.rate / self.hz) as f64),
            None => Singing::default(),
        };
        self.newest = 1 - self.newest;
        self.decks[self.newest] = Deck {
            singing,
            held_from: piece[piece::HELD_FROM],
            end: piece[piece::END],
            at: from,
            holds,
            to: 1.0,
            moves: 1.0 / fade,
            ..Deck::off()
        };
    }

    /// Starts the line: the first piece starts now, and its note is due when the pieces
    /// before its held sound are over.
    fn start(&mut self, words: Words, set: &Settings, bank: &Bank) {
        let first = words.note(self.c.at);
        self.late = first.map_or(0.0, |first| bank.before(Some(first), self.key(first, set))) as f64;
        self.due = self.clock + self.late;
        self.enter(words, set, bank);
    }

    /// Starts on the piece it has got to. Sets how long it is until the next one starts.
    ///
    /// Each piece has a frame that is due at a time, and the part of it before that frame is
    /// its lead. The held piece of a note is due on the note. A piece starts where the piece
    /// before it is due, and so its lead is sung over what comes after that frame of the
    /// other: the two are the same sound, sung twice in the bank. The pieces after the held
    /// one are due from where the held sound ends, and that is set so that the last of them
    /// is due where the next note starts, or where the note ends if a silence follows it.
    /// Where there is not the time for all of a lead, the first part of it is left out.
    fn enter(&mut self, words: Words, set: &Settings, bank: &Bank) {
        let Some(note) = words.note(self.c.at) else {
            self.c.ending = Ending::Cut;
            return;
        };
        let (all, held) = (pieces(note), note[sung::VOWEL] as usize);
        let key = self.key(note, set);
        let next = words.note(self.c.at + 1).filter(|_| !self.c.only && self.c.at + 1 != words.before());
        // How long before it is due the first piece of the next note starts.
        let next_starts = bank.before(next, next.map_or(key, |next| self.key(next, set)));
        let (due, now) = (self.due, self.clock);
        // The step that the note is on.
        let step = due - self.late;
        (self.breath, self.on_held) = (0.0, false);
        let Some(number) = all.get(self.piece) else {
            // A silence: until the pieces that start the next note. A breath by itself is as
            // long as a breath is.
            let a_breath = bank.pieces.breath.and_then(|breath| bank.pieces.piece(breath));
            let breath =
                a_breath.map_or(set.frames(BREATH_IN.ms), |breath| bank.frames(breath, piece::START, piece::END));
            let until_next = step + note[sung::STEPS].max(0.0) * set.step as f64 - now - next_starts as f64;
            self.left = match self.c.slot == A_BREATH {
                true => breath,
                // A pause before the part in round brackets lasts until the key is let go.
                false if note[sung::STEPS] < 0.0 && self.c.key_down => f32::INFINITY,
                false => until_next.max(0.0) as f32,
            };
            // A held sound fades out. Anything else is sung to its end.
            for deck in self.decks.iter_mut().filter(|deck| deck.holds) {
                (deck.holds, deck.back) = (false, false);
                if deck.at >= deck.held_from {
                    deck.fade_out(set.frames(INTO_SILENCE_MS));
                }
            }
            if note[sung::SOUNDS] == sung::BREATH && set.breaths > 0.0 {
                // The singer takes a breath at the end of it, for as long as there is time.
                self.breath = breath.min(self.left);
                self.left -= self.breath;
            }
            return;
        };
        let Some(piece) = bank.piece(*number, key) else {
            // A piece that the bank does not have takes no time.
            self.left = 0.0;
            return;
        };
        let last = self.c.only || self.c.at + 1 >= words.len();
        // Another note is sung straight after this one.
        let goes_on = next.is_some_and(|next| next[sung::SOUNDS] > 0.0);
        let steps = if self.c.only { sung::HELD } else { note[sung::STEPS] };
        let held_for_the_key = steps < 0.0 && self.c.key_down;
        // When the note is over: one that was to be held, with the key up already, lasts a step.
        let over = step + (if steps < 0.0 { 1.0 } else { steps }) * set.step as f64;
        let after = &all[(held + 1).min(all.len())..];
        self.on_held = self.piece == held;
        if self.on_held {
            // What comes after the held sound is due so that the next note starts where the
            // last of it is due. With no note after it, the last of it is due where the note
            // ends: it does not run on into the silence and make what comes then late.
            let room = if goes_on { next_starts } else { 0.0 } + bank.leads(after.get(1..).unwrap_or(&[]), key);
            self.vowel_ends = if held_for_the_key { f64::INFINITY } else { over - room as f64 };
        } else if self.piece > held && self.vowel_ends == f64::INFINITY {
            // The key was let go: there is time for the end of the lead of this piece.
            self.vowel_ends = now + (bank.lead(piece).min((piece[piece::FADE] / bank.own) as f32)) as f64;
        }
        let vowel_ends = self.vowel_ends;
        // When this piece is due.
        let due_now = match self.piece <= held {
            true => due - bank.leads(&all[self.piece + 1..(held + 1).min(all.len())], key) as f64,
            false => vowel_ends + bank.leads(&all[held + 2..=self.piece], key) as f64,
        };
        // The first part of its lead is left out if it starts late.
        let lead = bank.lead(piece);
        let late = (now - (due_now - lead as f64)).clamp(0.0, lead as f64) as f32;
        let lead = lead - late;
        let ends = !self.on_held && self.piece + 1 == all.len() && !goes_on;
        let fade = ((piece[piece::FADE] / bank.own) as f32).min(lead);
        self.sound(piece, piece[piece::START] + late as f64 * bank.own, !ends, fade, set, bank);

        if !self.on_held {
            self.left = match ends && last {
                // The last piece of the line is sung to its end.
                true => ((piece[piece::END] - piece[piece::START]) / bank.own) as f32 - late,
                // What comes after it starts where it is due. Before a silence it is left to
                // ring, and the line goes on. It has the time of the shortest fade at least:
                // the piece after it takes the place of what is fading out now.
                false => lead.max(set.frames(SHORTEST_FADE_MS)),
            };
            return;
        }
        self.sway.sung_for = 0.0;
        if held_for_the_key {
            self.left = f32::INFINITY;
        } else if steps == 0.0 && last {
            // The last note of the part in round brackets dies away from its start.
            (self.left, self.c.ending) = (f32::INFINITY, Ending::Dying { fast: false });
        } else {
            // The piece after it starts its lead before the held sound ends. With none, the
            // next note starts, or the silence after the note.
            let then = match after.first().and_then(|number| bank.piece(*number, key)) {
                Some(after) => vowel_ends - bank.lead(after) as f64,
                None => over - if goes_on { next_starts as f64 } else { 0.0 },
            };
            self.left = ((then - now) as f32).max(lead + set.frames(SHORTEST_VOWEL_MS));
        }
    }

    /// The breath in of a silence: the end of the one the bank has, for as long as there is
    /// time, or one that is made.
    fn breathe(&mut self, set: &Settings, bank: &Bank, frame: usize) {
        match bank.pieces.breath.and_then(|breath| bank.pieces.piece(breath)) {
            Some(piece) => {
                let from = (piece[piece::END] - self.left as f64 * bank.own).max(piece[piece::START]);
                self.sound(piece, from, false, 0.0, set, bank);
                self.decks[self.newest].breath = true;
            }
            None => {
                self.made = vocal::Singer::of_a_breath(&self.c, &set.made, self.left);
                self.made_from = frame;
            }
        }
    }

    /// The piece it was on is over: moves to what comes after it. `frame` is the frame of the
    /// stretch that is being sung.
    fn next(&mut self, words: Words, set: &Settings, bank: &Bank, frame: usize) {
        let Some(note) = words.note(self.c.at) else {
            self.c.ending = Ending::Cut;
            return;
        };
        let (all, held) = (pieces(note), note[sung::VOWEL] as usize);
        if self.breath > 0.0 {
            // The quiet part of a silence is over.
            (self.left, self.breath) = (self.breath, 0.0);
            return self.breathe(set, bank, frame);
        }
        self.piece += 1;
        if self.piece < all.len() {
            return self.enter(words, set, bank);
        }
        if self.c.only || self.c.at + 1 >= words.len() {
            // The line is over. A held sound dies away, and anything else stops.
            let fast = self.c.short || all.is_empty() || held + 1 < all.len();
            (self.left, self.c.ending) = (f32::INFINITY, Ending::Dying { fast });
            return;
        }
        // A note that is sung straight on from this one keeps this pitch until it is due.
        let ended_at = self.c.written(words, f64::INFINITY, set.step, set.root, set.pitched);
        self.was_at = (!all.is_empty()).then_some(ended_at);
        (self.c.at, self.piece) = (self.c.at + 1, 0);
        if self.c.at == words.before() {
            // What is sung once the key is let go comes as soon as its first pieces allow.
            let first = words.note(self.c.at);
            self.due = self.clock + bank.before(first, first.map_or(ended_at, |first| self.key(first, set))) as f64;
        } else {
            let steps = note[sung::STEPS];
            self.due += (if steps < 0.0 { 1.0 } else { steps }) * set.step as f64 - self.late;
        }
        self.late = 0.0;
        self.enter(words, set, bank);
    }

    /// Works out the pitch: once in `SLOW` frames.
    fn slow(&mut self, words: Words, set: &Settings) {
        let since = self.clock - self.due;
        let own = self.c.written(words, since, set.step, set.root, set.pitched);
        // The pieces of a note start before it is due. Until then they are sung at the pitch
        // of the note before it.
        let aim = self.was_at.filter(|_| since < -(set.glide_ahead as f64)).unwrap_or(own);
        self.c.tune = if self.tuned { self.c.tune + (aim - self.c.tune) * set.glide } else { aim };
        self.tuned = true;
        let turned = SLOW as f32 / set.rate;
        let (wobble, drift) = self.sway.next(turned, set.rate, set.vibrato, set.vibrato_hz, set.drift);
        self.hz = self.c.hz * noot_dsp::semitones(self.c.tune - self.c.step as f32 + wobble + drift);
    }

    /// Adds what it sings into the two sides.
    fn sing(&mut self, left: &mut [f32], right: &mut [f32], words: Words, set: &Settings, bank: &Bank) {
        self.made_from = 0;
        let mut over = false;
        for (frame, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            if self.c.let_go {
                (self.c.let_go, self.c.key_down) = (false, false);
                // The sound that was held for the key ends here.
                if self.left == f32::INFINITY && self.c.ending == Ending::No {
                    self.left = 0.0;
                }
            }
            if self.left <= 0.0 && self.c.ending == Ending::No {
                self.next(words, set, bank, frame);
            }
            let look = self.frame.is_multiple_of(SLOW);
            if look {
                self.slow(words, set);
            }
            self.frame = self.frame.wrapping_add(1);
            (self.left, self.clock, self.sway.sung_for) = (self.left - 1.0, self.clock + 1.0, self.sway.sung_for + 1.0);

            let hz = self.hz;
            let sounding = self.decks.iter_mut().filter(|deck| deck.sounds());
            let voice: f32 = sounding.map(|deck| deck.next(bank, hz, set, look)).sum();
            self.loud += match self.c.ending {
                Ending::No => (1.0 - self.loud) * set.attack,
                Ending::Dying { fast: false } => -self.loud * set.release,
                Ending::Dying { fast: true } => -self.loud * set.consonant_ends,
                Ending::Cut => -self.loud * set.cut,
            };
            let level = 1.0 + 0.15 * set.drift * (TAU * self.sway.drift[1]).sin();
            let out = voice * self.loud * self.c.velocity * level * LEVEL;
            let [to_left, to_right] = self.c.place.next(set.pan);
            *l += out * to_left;
            *r += out * to_right;
            if self.c.ending != Ending::No && self.loud < 0.0005 {
                over = true;
                break;
            }
        }
        if self.made.sings() {
            if self.c.ending == Ending::Cut {
                self.made.cut();
            }
            let from = self.made_from.min(left.len());
            self.made.breathe(&mut left[from..], &mut right[from..], &set.made);
        }
        // A voice is free once it has stopped and the breath it made is over.
        if over && !self.made.sings() {
            self.c.started = 0;
        }
    }
}

pub struct Uta {
    rate: f32,
    choir: Choir<Singer>,
    gain: f32,
}

const ABOUT: &str = "Sings the words in its slots with a recorded voice, from a voice bank made for the UTAU \
program. Choose the folder or the zip file of a bank. The project names the bank and holds nothing of it, so the \
bank has to stay where it is. The kind of bank is worked out from the names of its pieces. For a bank of Japanese \
syllables, type kana or Latin letters: ka ze ga. For a bank of English sounds, type English words. The language \
of the words can also be chosen: a bank of Japanese syllables then sings English words with the syllables that \
are nearest to them, so that \"street light\" is sung as \"su to ri to, ra i to\". For any other \
bank, type the names of its pieces. The name of a piece can always be written between slashes: /- ka/. The rest \
is as on VocalNoot. Marks in square brackets give the letters before them a pitch and a length in steps: \
ka[C4:3]ze[E4:1]. What is in round brackets at the end is sung when the key is let go. A comma is a pause of one \
step in which the singer takes a breath, and a full stop is a silent one. A slot can also be sung one syllable \
for each note of its track, at the pitch of the note: then the pattern has the tune.";

const ABOUT_PARAMS: [Str; 17] = [
    Str::new(
        "Pitched: a track of a pattern sings one slot, and the note says how far above or below the root note \
all of it is sung. Fixed: each slot has a key of its own, and is sung at the pitches written in it.",
    ),
    Str::new("Pitched, a note here sings a slot as it is written. A slot with no pitches is sung at the note played."),
    Str::new("Fixed, the key that sings slot 1. The other slots follow it, one key each."),
    Str::new("How long one step of the lengths in the slots lasts. In beats, it follows the tempo."),
    Str::new(
        "The size of the throat. The middle is as it was recorded, lower is smaller. It does not change the pitch.",
    ),
    Str::new("How far the pitch of a held note wobbles. It comes in a moment after the note starts."),
    Str::new("How fast the pitch wobbles."),
    Str::new("Small, slow, uneven changes of pitch and loudness. At nothing a held note is dead straight."),
    Str::new("How long the pitch takes to go from one note to the next in a line, and to a note that slides."),
    Str::new("How long the sound takes to die away when the key is let go."),
    Str::new("How loud the parts with no pitch are: s, t, k and the like. As recorded at 0.8."),
    Str::new("How many notes can sing at once."),
    Str::new("How loud it is."),
    Str::new(
        "For a slot that is sung one syllable for each note. After its last syllable a track starts the line \
again, or it stops: it then sings nothing more until its pattern is at its top again.",
    ),
    Str::new(
        "How loud the breaths are that the singer takes: at a comma in a line, and where a pattern has the \
effect B. A breath that the bank has is used, and one is made for a bank with none. At nothing there are none.",
    ),
    Str::new("Which voice of the bank sings, where a bank has more than one: a soft one beside its usual one."),
    Str::new(
        "What the Latin letters in the slots are read as. Of the bank: as the bank is. English: English words. A \
bank of Japanese syllables sings them with the syllables that are nearest to them. Japanese: syllables, as ka ze \
ga. A bank of English sounds sings them with the sounds that are nearest to them. Kana is always Japanese.",
    ),
];

impl Module for Uta {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.uta", "UtaNoot")
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::switch("slots", &PLAYEDS, 0),
            Param::new("root note", "note", 0.0, 127.0, 60.0),
            Param::new("first key", "note", 0.0, 127.0, 60.0),
            Param::new("step", "ms", 20.0, 2000.0, 125.0).exponential(),
            Param::new("size", "", 0.0, 1.0, 0.5),
            Param::new("vibrato", "", 0.0, 1.0, 0.3),
            Param::new("vibrato rate", "Hz", 3.0, 9.0, 5.5),
            Param::new("drift", "", 0.0, 1.0, 0.3),
            Param::new("glide", "ms", 1.0, 1000.0, 60.0).exponential(),
            Param::new("release", "ms", 10.0, 5000.0, 300.0).exponential(),
            Param::new("consonants", "", 0.0, 1.0, 0.8),
            Param::new("voices", "", 1.0, VOICES as f32, 4.0),
            Param::new("volume", "dB", -60.0, 6.0, -6.0),
            Param::switch("after the last", &AFTERS, 0),
            Param::new("breaths", "", 0.0, 1.0, 0.5),
            Param::switch("voice", &BANK_VOICE, 0),
            Param::switch("language", &LANGUAGES, 0),
        ])
        .sample_slots(1);
    const HELP: Help = Help::new(ABOUT, &ABOUT_PARAMS);
    const LISTING: Listing = Listing::new(group::VOICE).effects(&crate::choir::EFFECTS);
    const PARTS: &'static [Part] = &[
        Part::bank("voice bank", &[VOICE as u32, LANGUAGE as u32]),
        Part::text("slots and words", &[SLOTS as u32]),
        Part::group("slots and words", &[PLAYED as u32, AFTER as u32, ROOT as u32, FIRST_KEY as u32, STEP as u32]),
        // The switch has the name of the group, so its row is the name.
        Part::group("voice", &[VOICE as u32, SIZE as u32, CONSONANTS as u32, BREATHS as u32]),
        Part::group("pitch", &[VIBRATO as u32, VIBRATO_SPEED as u32, DRIFT as u32, GLIDE as u32]),
    ];
    const PRESETS: &'static [Preset] = &[
        Preset::new("As recorded", &[]),
        Preset::new("Smaller", &[Set::new(SIZE, 0.35)]),
        Preset::new("Larger", &[Set::new(SIZE, 0.7)]),
        Preset::new("Robot", &[Set::new(VIBRATO, 0.0), Set::new(DRIFT, 0.0), Set::new(GLIDE, 1.0)]),
        Preset::new("Soft choir", &[Set::new(RELEASE, 900.0), Set::new(CONSONANTS, 0.4), Set::new(SINGERS, 8.0)]),
    ];

    fn new() -> Self {
        Self { rate: 48_000.0, choir: Choir::new(), gain: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        left.fill(0.0);
        right.fill(0.0);
        let set = Settings::new(p.params, self.rate);
        let sample = p.samples.slot(0);
        let bank = Bank { sample, pieces: p.pieces, own: sample.map_or(1.0, |sample| sample.rate / self.rate as f64) };
        let played = Played {
            fixed: p.params[PLAYED].round() == FIXED,
            root: set.root,
            first_key: p.params[FIRST_KEY].round() as i32,
            stops: p.params[AFTER].round() == STOP,
            voices: p.params[SINGERS].round() as usize,
            breaths: set.breaths > 0.0,
            with_no_words: &NOTHING,
        };
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(&mut left[from..to], &mut right[from..to], &p.text, &set, &bank);
            self.choir.event(e, &played, &p.text, |voice, words| voice.start(words, &set, &bank));
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..], &p.text, &set, &bank);

        let target = db_to_gain(p.params[VOLUME]);
        let glide = approach(20.0, self.rate);
        for (l, r) in left.iter_mut().zip(right) {
            self.gain += (target - self.gain) * glide;
            *l *= self.gain;
            *r *= self.gain;
        }
    }
}

impl Uta {
    fn render(&mut self, left: &mut [f32], right: &mut [f32], text: &Text, set: &Settings, bank: &Bank) {
        for singer in self.choir.singers.iter_mut().filter(|singer| singer.c.started > 0) {
            singer.sing(left, right, Words::of(text, singer.c.slot, &NOTHING), set, bank);
        }
    }
}
