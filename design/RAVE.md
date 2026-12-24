# Rave: a synth for stabs and hoovers

Asked for on 2026-12-24: "do some research for a "Rave" input module - this should be aimed at generating "rave stabs" and other similar sounds (hoover?) - don't try and emulate any rave piano effects, just the synth ones, create a plan with what parameters would be tweakable."

This file is the research, the plan and the list of settings. The answers of the user to the questions of the plan are at the end.

## 1. What the sounds are

### The hoover

The hoover is the patch "What the" of the Roland Alpha Juno (1985), made by Eric Persing [29]. A dump of the patch [1] gives its values. The reading of them:

- One oscillator gives three waves at once: a pulse whose width is moved by a slow wave, a saw that is chopped by such a pulse, and a pulse two octaves down [1][2].
- The chopped saw is the important part [29]. The ramp is cut off by a pulse that is one octave higher. While that pulse is low, the output stays low. So each cycle has two flat holes, and the sound has a strong octave in it [4][5][6].
- One envelope moves the pitch, the filter and the level together [1]. The pitch starts low, rises fast, settles, and falls again when the key is let go. A copy of the patch in code [3] gives times: 31 ms low, 95 ms up to about 5 semitones, 460 ms to settle, 250 ms to fall.
- The filter has no resonance [1].
- A chorus is on. It has two delay lines, one for each side, and the second moves the opposite way [3][10]. Its rate in the patch is about 1.45 Hz [3].
- Players stack the patch in octaves from one key [8][9].
- "Mentasm" (Second Phase, 1991) is the patch played with the pitch-bend wheel, sampled into a Casio FZ-1, with the filter of the sampler moved by hand [12].

### The stab

A stab is one chord that was sampled and is played from one key [14][15].

- All the notes of the chord move by the same interval, so the chords leave the key of the song. A lower key plays the sample slower: the envelope is longer and the sound is rougher. The tone of the filter moves with the key [15].
- The chords that the sources name: a minor chord with its root doubled an octave and two octaves down [16][17], a minor 7th [15][18], a major chord [19].
- The synth under the sample is simple: saws a few cents apart (5 to 10), often a copy an octave up and a sub [18][19]. The filter starts closed and its envelope has no attack and a decay of about half a second [17].
- The samplers: Akai S900 (12 bits, 7.5 to 40 kHz) and S950 (to 48 kHz) [21], Akai S1000 (22.05 or 44.1 kHz) [23], E-mu SP-1200 (12 bits, 26.04 kHz) [23], Roland W-30 (12 bits) [24], Fairlight (8 bits) [20]. Tutorials crush the result to 12 or 8 bits [16].

### Sounds beside them

- **Reese bass:** two saws 15 to 30 cents each side of the note, one note at a time, a low-pass at about 650 Hz with a little resonance [25].
- **Stacked saws:** saws over several octaves, some voices a little out of tune, a pitch envelope on some [26][27].
- **Fifths:** a second oscillator 7 semitones up [28].

### What is not known

- The times of the envelope of the hoover differ between two sheets of the patch (99/78/75/92 against 79/58/55/72) [1][8]. No source gives them in seconds, and none gives the range of the pitch envelope in semitones. The times of [3] are the choice of the person who made that copy.
- No source gives the rate of the wave that moves the width (102 of 127) in Hz. The chorus figures are from [3] alone.
- The pages [2] and [28] were read as search excerpts only.
- No source gives figures for how a real sampler of that time changes the pitch.

The Rave synth is therefore set by these figures where there are any, and by ear where there are none. Nobody has listened to it yet.

## 2. The engine

A key plays a **stack**: the notes of the chord, each as one to four voices a little out of tune. All of a stack goes through one filter and one envelope, as a sampled chord does.

1. **Voice.** One phase gives the saw, the pulse and the sub, so they stay in step, as in the Alpha Juno. The saw is plain or chopped. The edges of all three are rounded just enough to keep false tones out (polyBLEP). The corners of the chopped saw are not rounded: they are weak.
2. **Width.** A triangle wave moves the width of the pulse and of the chop.
3. **Pitch.** A note starts a number of semitones from its pitch and comes to it over a time. When the key is let go, the pitch falls by a number of semitones over the release. A glide slides from the note before. A bend moves all the notes that sound: this is the wheel of Mentasm.
4. **Filter.** A low-pass of 24 dB an octave (the ladder filter of the acid synth) and a high-pass of 12 dB an octave. The filter envelope has no attack: it starts at the top and falls to a level.
5. **Envelope.** Attack, decay, sustain, release for the level.
6. **Sampled.** With this switch on, the stack is a recording that was made at middle C. Another key plays it faster or slower, so every time in it changes with the key: the envelopes, the bend at the start, the wave that moves the width. The cutoff moves with the key too. The sound is then held at the sample rate of the sampler, which also moves with the key, and cut to a number of bits. There is no smoothing between the samples: that gives the rough edge of the early samplers.
7. **Chorus.** Two delay lines, one for each side, moved in opposite ways by a triangle wave, 1.7 to 5.4 ms long (the figures of the Juno-60 [11]).

Six keys can sound at once. A stack has 20 voices at the most (a chord of five notes, four voices each).

## 3. The settings

| # | Setting | Range | New module | What it does |
|---|---|---|---|---|
| 0 | saw | 0 to 1 | 1 | The level of the saw |
| 1 | saw shape | plain, chopped | plain | Chopped is the saw of the hoover |
| 2 | pulse | 0 to 1 | 0 | The level of the pulse |
| 3 | width | 5 to 95 % | 50 % | The width of the pulse and of the chop. 50 % is a square |
| 4 | width move | 0 to 1 | 0 | How far the slow wave moves the width |
| 5 | width rate | 0.05 to 20 Hz | 2.5 Hz | How fast it moves |
| 6 | sub | 0 to 1 | 0.4 | The level of the sub: a square under the note |
| 7 | sub octave | -1, -2 | -1 | One octave down or two |
| 8 | noise | 0 to 1 | 0 | The level of the hiss |
| 9 | chord | single note, octaves, fifth, minor, major, minor 7th, minor 9th, sus 4 | minor | What one key plays |
| 10 | unison | 1 to 4 | 3 | Voices for each note of the chord |
| 11 | detune | 0 to 100 cents | 10 | How far the outer voices are from the note |
| 12 | bend from | -24 to 24 semitones | 0 | Where a note starts |
| 13 | bend time | 1 to 4000 ms | 500 | How long it takes to come to its pitch |
| 14 | fall | -24 to 24 semitones | 0 | Where the pitch goes after the key is let go |
| 15 | glide | 0 to 2000 ms | 0 | The slide from the note before |
| 16 | keys | many, one | many | One: a new note takes the sound of the old one over |
| 17 | cutoff | 20 Hz to 20 kHz | 400 Hz | The low-pass filter. Up and down in the pad |
| 18 | resonance | 0 to 1 | 0.15 | How much it rings |
| 19 | filter env | -5 to 5 octaves | 4 | How far the filter envelope moves the cutoff |
| 20 | filter decay | 1 to 5000 ms | 500 | How long the filter envelope takes to fall |
| 21 | filter sustain | 0 to 1 | 0 | Where it settles while the key is held |
| 22 | low cut | 20 to 2000 Hz | 20 Hz | Takes the low end away. It was "high-pass" until the review of 2026-12-24 (`MODULE_REVIEW.md`) |
| 23 | attack | 0.5 to 5000 ms | 1 | The envelope of the level |
| 24 | decay | 1 to 5000 ms | 600 | |
| 25 | sustain | 0 to 1 | 0.5 | |
| 26 | release | 1 to 10 000 ms | 200 | |
| 27 | sampled | off, on | off | The stack as a recording at middle C |
| 28 | sample rate | 4 to 48 kHz | 26 kHz | The rate of the sampler |
| 29 | bits | 4 to 16 | 12 | The bits of the sampler |
| 30 | chorus | 0 to 1 | 0.3 | How much chorus |
| 31 | chorus rate | 0.1 to 10 Hz | 0.5 Hz | How fast it moves |
| 32 | bend | -12 to 12 semitones | 0 | Bends every note that sounds. Across in the pad |
| 33 | volume | -60 to 6 dB | -12 dB | |

**The chords**, in semitones from the key: single note 0. Octaves -12, 0, 12. Fifth 0, 7. Minor -12, 0, 3, 7. Major 0, 4, 7. Minor 7th 0, 3, 7, 10. Minor 9th 0, 3, 7, 10, 14. Sus4 0, 5, 7.

**The pad.** Up and down is the cutoff. Across is the bend, with the middle in tune. Both are settings, so a pattern column, an automation track, a modulator or the MIDI hardware can move them.

**Parts of the panel:** the pad, and the envelope of the level as a drawing.

## 4. The presets

| Preset | What it is |
|---|---|
| Hoover | Chopped saw, pulse with the width moved, sub two octaves down, octaves, the pitch rises from 9 semitones under and falls back at the release, chorus at 1.45 Hz |
| Dominator | A darker hoover with a faster rise from an octave under, and a slow chorus |
| Mentasm | The hoover with one key at a time, a glide, and sampled at 18 kHz and 12 bits. Play the bend in the pad |
| Minor stab | A new module: three saws 10 cents apart on a minor chord, a filter that falls shut in half a second |
| Sampled 7th | A minor 7th, sampled at 26 kHz and 12 bits |
| Lo-fi major | A major chord, sampled at 12 kHz and 8 bits |
| Reese | Two saws 30 cents each side, one key at a time, a low-pass at 650 Hz |
| Fifths | A fifth with a glide, for leads |

The rise of the hoover, 9 semitones in 550 ms, is worked out from the times of [3]: it is about half way after 95 ms. The rate of the width, 2.5 Hz, is a guess from the scale of the chorus rate. The rate and bits of "Mentasm" are a choice: no source gives those of the record.

## 5. Tests

- A key sounds at its pitch. Each chord sounds its notes and no others.
- The chopped saw has more of the octave than the plain saw. The width changes the tone.
- Unison with detune beats, and with no detune it does not.
- A note with "bend from" starts at that pitch and is at its own pitch after the bend time. After the key is let go the pitch falls.
- The bend moves a note that sounds. In the middle it is in tune.
- The filter envelope falls: a stab is bright at its start and dull later.
- Sampled: at middle C the times are as with the switch off. An octave down, the filter envelope takes twice as long. Fewer bits make more noise. A lower rate gives tones that the clean sound has not.
- One key at a time: a new note takes the old one over.
- The chorus makes left and right differ. With none they are the same.
- Every preset sounds, and stays in range.

## 6. Not built

- The piano of rave records. The user asked for the synth sounds only.
- An orchestra hit, a choir and other samples of records. The module makes its sound itself and loads no sample.
- A root key for "sampled" other than middle C.
- The second-order rounding of the corners of the chopped saw.
- Time stretch as on the Akai S950.

## 7. The answers of the user (2026-12-24)

- A chord from one key: "Yes, a chord setting".
- The sound of a sampler: "Built into the module".
- The pad: "Filter and pitch bend".
- After the plan: "Build it in this session".

## Sources

- [1] https://llamamusic.com/mks50/Alpha_HS_APR_Patch_Sample_Printout.PDF
- [2] https://www.scribd.com/document/588947035/ReDominator-Manual-1-0p
- [3] https://docs.rs/wavegraph-hoover/latest/wavegraph_hoover/
- [4] https://www.kvraudio.com/forum/viewtopic.php?t=420194&start=90
- [5] https://www.elektronauts.com/t/syntakt-patch-requests-alpha-juno-2-hoover/198696
- [6] https://www.kvraudio.com/forum/viewtopic.php?p=9025502
- [8] https://forum.vintagesynth.com/viewtopic.php?t=53035
- [9] https://en.wikipedia.org/wiki/Hoover_sound
- [10] https://www.polynominal.com/Roland-Mks50/index.html
- [11] https://github.com/pendragon-andyh/Juno60/blob/master/Chorus/README.md
- [12] https://daily.redbullmusicacademy.com/2014/05/key-tracks-mundo-muzique-on-mentasm
- [14] https://blog.wavosaur.com/rave-generator-vst-free-90s-stab-synth/
- [15] https://www.attackmagazine.com/technique/passing-notes/sampled-chords/
- [16] https://www.attackmagazine.com/technique/synth-secrets/make-rave-stabs-like-the-landlord-stab/
- [17] https://www.musicradar.com/tuition/tech/how-to-build-a-classic-90s-rave-stab-in-kontakt-622498
- [18] https://musicradar.com/how-to/rave-chord-stab
- [19] https://www.musicradar.com/how-to/how-to-create-90s-rave-style-sampled-chords
- [20] https://en.wikipedia.org/wiki/Orchestra_hit
- [21] https://en.wikipedia.org/wiki/Akai_S950
- [23] https://www.kvraudio.com/forum/viewtopic.php?p=9150327
- [24] https://en.wikipedia.org/wiki/Roland_W-30
- [25] https://www.native-instruments.com/blogs/blog/reese-bass
- [26] https://www.musicradar.com/tuition/tech/how-to-create-a-hoover-sound-in-sylenth1-608251
- [27] https://www.staub-audio.com/products/staub/
- [28] https://www.musicradar.com/tuition/tech/old-school-synth-tips-34089
- [29] https://www.musicradar.com/music-tech/synths/whats-a-hoover-sound-designer-eric-persing-didnt-know-hed-created-a-classic-roland-synth-preset-until-he-was-asked-to-make-it-again
