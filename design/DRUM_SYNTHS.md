# Drum synths: what there could be, and the metal drums

Asked for on 2026-12-24: "can you research and suggest other drum synths, there's only one option at the moment, although most drums are likely to be sample-based. I'd be interested in a 'metallic' drum kit, designed to sound like metal being hit. Can you build anything that is obvious."

This file is the research, the suggestions, the plan of the Metal drums (`crates/noot-modules/src/metal/v1/mod.rs`), which were built first, and what the three other suggestions became (section 4).

Two research helpers read the sources. The figures here are as they reported them. Each source has a mark: [P] a paper, a manual or source code, [M] a magazine, [F] a forum, [B] a blog, [S] seen as a search excerpt only. Where a figure is a choice and not from a source, the text says so.

## 1. The kinds of drum synth

The program has one: the Drum synth. It is of the first kind in this list.

1. **Analog drum machines** (Roland TR-808 and TR-909). Each drum is a small circuit of its own.
   - The kick of the 808 is a filter that rings when a pulse hits it, near 50 Hz. For about 6 ms its pitch is more than an octave higher, which the authors say makes it "punchier" [1][P].
   - The kick of the 909 is a saw that is shaped to a sine, with a pitch envelope, a noise and a click [2][M]. A model in code has a pitch envelope of 8 to 40 ms from up to 4.5 times the pitch [3][P].
   - A snare is two or more tones and a band of noise. A model of the 808 has five tones at 1, 2, 3.18, 4.16 and 5.62 times the pitch [4][P].
   - The cymbal and the hats of the 808 are six square waves that do not fit each other: 205.3, 369.6, 304.4 and 522.7 Hz, and two that are trimmed to 800 and 540 Hz. They go through band-pass filters near 3440 and 7100 Hz [5][P]. The 909 used samples for its cymbals [6][M].
   - A clap is a band of noise at about 1.1 kHz that starts three or four times, about 10 ms apart, and then rings [7][B][8][F].
2. **FM drums** (Elektron Machinedrum EFM, Model:Cycles). One wave bends another. A kick, a snare, a hat and a cymbal are the same engine with other numbers. The eight knobs of the EFM kick are pitch, decay, ramp, ramp decay, mod, mod frequency, mod decay and mod feedback [9][P]. Chowning gives a bell as two waves at 200 and 280 Hz [10][P].
3. **Tone, noise and click** (Simmons SDS-V, Nord Drum). One free voice in three parts: a tone with a pitch bend, a filtered noise and a click. The Simmons has noise level, tone level, bend, decay, noise tone and click [11]. The Nord Drum 2 has the same three parts, with FM, drum-head and cymbal waves for the tone [12][P].
4. **Models of what is hit** (Mutable Instruments Elements and Rings, Ableton Collision, Machinedrum PI). A short hit goes into a bank of filters that ring, one for each way that the thing moves. The settings are those of a thing and not of a circuit: size, material, where it is hit, how hard the beater is [13][P][14][P][15][P].
5. **Kick tools** (Kick 2, PunchBox, Fruit Kick). A sine with a drawn pitch curve and a drawn level curve, one or more clicks, a distortion [16][P].
6. **Pinged filters** (Buchla and its followers). A filter near the point where it rings by itself, hit by a pulse. The cutoff is the pitch and the resonance is the time [17][B][S].
7. **Plucked noise** (Karplus and Strong). A short loop of noise with a filter in it gives a drum where the loop is long [18][P][S].

What other programs have: Ableton has eight small drum devices with five to eight knobs each, always with a pitch, a decay and a volume [19][P]. Bitwig has a device for each drum, with knobs such as tune, decay, punch, click and shape [20][P]. Reason has a tom of the Simmons kind [21][P]. SunVox has one fixed kit [22][P]. Renoise has no drum synth [23][S].

### What a kit of the first kind does not have

- Cymbals that convince. The analog method did not reach them: the 909 used samples [6].
- Bells and other metal. Gordon Reid calls real cowbells "difficult using subtractive techniques", and a bell needs overtones that are each tuned [24][M].
- A key that changes the tone and not only the level. A reviewer credits this with "a huge amount of dynamic expression" [25][M].
- A free voice. Users of drum synths say that they are tired of the "same old 808 and 909 sounds" [26][F].

## 2. Suggestions

In the order of what each adds to the Drum synth. The first was built at once. The user asked for the other three on 2026-12-25: section 4.

| # | Module | What it is | Why |
|---|---|---|---|
| 1 | **Metal drums** | A kit of twelve pieces of metal that are hit, each from a model of how it rings | Asked for. The furthest from what the Drum synth can do. **Built: section 3** |
| 2 | **FM drum** | A kit, or one voice, of two waves with feedback, a pitch ramp and a noise. Eight knobs to a drum, as the EFM | Zaps, FM kicks and snares, hard hats. The FM synth of the program has four operators and no pitch ramp, so it is not made for drums. **Built: section 4** |
| 3 | **Electronic drum** | One free voice: a tone with a bend, a filtered noise, a click. The toms of the Simmons are this | A drum that is not one of ten fixed ones. Several of them, each on a track of its own, are a kit. **Built: section 4** |
| 4 | **Kick** | A sine with a start pitch, an end pitch, a sweep time, a decay, a click, a drive and a tail that is a note | The kick of hard dance styles, which is played as a bass line. The EDM Bass has two presets of this kind ("808", "Hard kick"), so this adds the least. **Built: section 4** |

Not suggested: a cymbal synth of its own. A crash cymbal has more than 100 ways of moving and they feed each other, so a simple model does not reach it [27][P]. The plate and the sheet of the Metal drums are not cymbals.

## 3. The Metal drums

### What makes a sound metal

- **It rings for long.** Listeners told steel from wood by how long a bar rang, and less by its pitch. A steel bar at 1 kHz rings for about 3 seconds, and a wooden one for about 20 ms [28][P].
- **Its high overtones ring nearly as long as its low ones.** In wood, an overtone ten times higher dies about 100 times sooner [29][P]. In a steel sheet that was measured, it dies about 4 times sooner: its ring time goes down with the pitch to the power 0.6 [30][P].
- **Its overtones do not fit each other.** A bar that is free at both ends has overtones at 1, 2.757, 5.404 and 8.933 times its lowest [31]. A plate, a lid and a bell each have their own set (the table below).
- **Some overtones come in pairs that beat.** A small bell that was measured has overtones at 1312.0 and 1314.5 Hz, at 2353.3 and 2362.9 Hz, and so on [32].
- **A thin piece that is hit hard bends its pitch.** Large flat gongs glide down by up to 3 semitones after a hard hit [33][P]. A tam-tam starts as a dull thump and blooms over about a second into a wide shimmer [34][P].
- **Loose parts sizzle,** and the sizzle stops at once when the piece no longer moves enough to lift them [35][S].

### The pieces

Which piece a note plays goes by the name of the note, in any octave, as in the Drum synth. Each piece stands where the drum of the Drum synth stands that does the same work, so a pattern for one kit plays on the other.

| Note | Piece | Its work in a kit | Its overtones | From |
|---|---|---|---|---|
| C | barrel | kick | 1, 2.08, 3.41, 3.89, 5.00, 5.95, 6.82, 8.28, 8.72, 8.88, 10.87, 11.75: a round plate that is held at its edge | Theory [36][S]. Only two of the first six were checked against a source. The last six are from memory of the same table and were not checked |
| C sharp | bar | rimshot | 1, 2.757, 5.404, 8.933, 13.34: a bar that is free at both ends | Theory [31] |
| D | lid | snare | 1, 3.2, 6.23, 6.27, 9.92, 14.15: a pot lid | [32], which does not say who measured it |
| D sharp | chain | clap | Many small hits, each on two of six tones at 1000, 1483, 1800, 2546, 2630 and 3897 Hz | The six tones are in the ratios of the six square waves of the cymbal of the TR-808 [5]. Their pitch is a choice, and the chain has no pitch setting. The way of making many hits is that of [37][P] |
| E | can | a second snare | 1, 2.77, 3.85, 5.81, 9.72: a drinks can | The values of a designer, with no measurement [37][P] |
| F, G, A | pipes | toms | 1, 2.71, 5.19, 8.32, 11.98, 16.06: tubes that were measured | [38], a careful measurement of 233 tubes |
| F sharp | tick | closed hat | The plate, held: it rings for a few hundredths of a second | |
| G sharp | anvil | cowbell | 1 and 1.004, 1.63, 2.76 and 2.77, 4.1, 5.43 and 5.47 | **A choice.** No measured anvil was found |
| A sharp | plate | open hat | 1, 1.729, 2.328, 3.906, 4.11, 6.30, 6.71, 7.34, 8.80, 10.07, 11.40, 13.92: a round plate that is free | Theory. The first, second, third, fourth, seventh and eighth are from [39][P]. The others are from memory of the same table and were not checked |
| B | sheet | crash | A flat sheet twice as long as it is wide, 14 overtones from 1 to 10.6, and a shimmer that blooms after the hit | The overtones are those of a sheet that rests on its edges, which is theory. The bloom is a choice that follows [34] |

The pipes are a fifth and an octave over the low pipe, as the toms of the Drum synth are. A hit on the tick stops the plate, as closing a hat does.

### How a piece is made

1. **The hit.** A short push, shaped as one hump. A short push has more high end. How long the beater is on the metal goes by the pitch of the piece: a soft mallet for 0.6 of one turn of its lowest tone, which gives little but that tone, and a steel hammer for 0.02 of a turn, which gives every overtone of the piece. So the beater does the same to a small piece as to a large one. This is a choice and not what a real beater does: a paper gives 0.8 to 1 ms for sticks on a plate [30], whatever the plate.
2. **The overtones.** Each is a tone that rings and dies away by itself. The hit starts all of them. A second hit on a piece that still rings adds to it and does not start it from nothing.
3. **How long each rings.** The lowest rings for the time of the piece's "ring" setting. A higher one rings for less: the time goes down with the pitch to a power. With "dull" at 0 the power is 0.4. In a new module it is 0.56, near the 0.6 of the steel sheet of [30]. With "dull" all the way up it is 2, which is wood [29].
4. **Pairs that beat.** A piece that is round is never quite round, so each of its overtones over the lowest is two tones a little apart. The two halves of the overtones of the lid are up to 1.2 % apart, of the can 1.5 %, of the barrel 1 %, of the plate 0.8 % and of the pipes 0.2 %. The bar, the anvil and the sheet have none of these: the pairs of the anvil are in its table. The amounts are choices.
5. **The bend.** A hit lifts the pitch of a thin piece and lets it fall back: the barrel, the lid, the plate and the sheet by all of "bend", the can by half of it. The bar, the pipes and the anvil are stiff and do not bend. A soft hit bends less: the bend goes by the square of how hard the key is hit. The pitch falls back as the piece gives up its energy.
6. **The rattle.** While the lowest tone of a piece moves more than 0.15 of what a full hit gives it, its loose parts add a band of noise around 4.5 kHz. It stops when the piece moves less than that: it does not fade. The lid rattles most, then the can, the sheet, the barrel and the plate.
7. **The chain** is not one hit. Small hits come fast at first, 3 ms apart, and then more and more slowly: each gap is 1.12 times the one before, with some chance in it. Each hit is on two of the six tones, which ring for 70 ms, and the later hits are softer.
8. **The sheet** has a band of noise around 3.5 kHz that comes up over a tenth of the ring time of the sheet and stays for as long as the sheet rings. It goes by the square of how hard the key is hit.
9. **A key that is hit harder** is louder, and it is a harder beater, so it is brighter. It bends more and rattles more.
10. **How loud a piece is.** The tones of a piece are made softer by one rule for all pieces, so that a hit with all force on a piece at level 1 is near full level.

Every hit from silence is the same: the noise starts at the same place each time.

### The settings

| # | Setting | Range | New module | What it does |
|---|---|---|---|---|
| 0 | barrel pitch | 30 to 200 Hz | 62 Hz | The lowest tone of the barrel |
| 1 | barrel ring | 50 to 4000 ms | 450 ms | How long it rings |
| 2 | barrel level | 0 to 1 | 0.9 | |
| 3 | bar pitch | 300 to 4000 Hz | 1250 Hz | |
| 4 | bar ring | 20 to 4000 ms | 350 ms | |
| 5 | bar level | 0 to 1 | 0.6 | |
| 6 | lid pitch | 100 to 1000 Hz | 260 Hz | |
| 7 | lid ring | 30 to 4000 ms | 400 ms | |
| 8 | lid level | 0 to 1 | 0.7 | |
| 9 | chain length | 30 to 2000 ms | 280 ms | How long the chain goes on falling |
| 10 | chain level | 0 to 1 | 0.7 | |
| 11 | can pitch | 150 to 2000 Hz | 420 Hz | |
| 12 | can ring | 20 to 2000 ms | 160 ms | |
| 13 | can level | 0 to 1 | 0.6 | |
| 14 | pipe pitch | 60 to 800 Hz | 150 Hz | The low pipe. The others are a fifth and an octave over it |
| 15 | pipe ring | 50 to 8000 ms | 900 ms | |
| 16 | pipe level | 0 to 1 | 0.7 | |
| 17 | plate pitch | 200 to 3000 Hz | 800 Hz | The tick and the plate |
| 18 | tick ring | 5 to 400 ms | 80 ms | |
| 19 | plate ring | 100 to 8000 ms | 1200 ms | |
| 20 | plate level | 0 to 1 | 0.5 | The tick and the plate |
| 21 | anvil pitch | 300 to 4000 Hz | 1100 Hz | |
| 22 | anvil ring | 50 to 8000 ms | 1400 ms | |
| 23 | anvil level | 0 to 1 | 0.5 | |
| 24 | sheet pitch | 40 to 600 Hz | 95 Hz | |
| 25 | sheet ring | 200 to 10 000 ms | 2500 ms | |
| 26 | sheet level | 0 to 1 | 0.6 | |
| 27 | beater | 0 to 1 | 0.7 | From a soft mallet to a steel hammer |
| 28 | dull | 0 to 1 | 0.1 | How much sooner the high overtones die. 0 is clean steel |
| 29 | bend | 0 to 3 semitones | 1 | How far a hard hit lifts the pitch of a thin piece |
| 30 | rattle | 0 to 1 | 0.4 | The loose parts |
| 31 | volume | -60 to 6 dB | -6 dB | |

The pitches and ring times of a new module are choices. No source gives them for scrap metal.

### The presets

| Preset | What it is |
|---|---|
| Scrapyard | A new module |
| Workshop | Small pieces, a hard beater, short rings, no bend: tools on a bench |
| Shipyard | Big pieces, low pitches, long rings, more bend |
| Tin cans | Dull and short, with much rattle |
| Bells | Clean steel that rings for long, with no rattle and no bend |
| Soft mallets | A soft beater: the low tones of each piece with little of its high end |

### Tests

17 tests in `crates/noot-modules/tests/modules.rs`, under "Metal drums: pieces of metal that are hit":

- The kit is silent until a hit. Each of the twelve notes plays its piece, in any octave, and no two notes play the same.
- A bar sounds at its pitch, with the overtones of a bar and none of those of a string. The pitch setting moves all of them.
- The three pipes are a fifth and an octave apart, with the second tone of a tube.
- The lowest tone of a piece is a thousandth of what it was after the time of its ring, and then the piece is silent. A higher tone dies a little sooner in clean steel and far sooner in dull metal.
- A harder beater gives more high tones. A key that is hit half as hard is softer and darker.
- A second hit adds to a piece that rings: in step with its tone the two add, and against it the hit all but stops the piece.
- Every hit on a piece that is silent is the same sound: the lid with its rattle, the chain, the sheet.
- The tick starts as the plate does and is over in 200 ms. It stops a plate that rings, and no other piece.
- A hard hit bends the lid up by the setting, and the pitch falls back. A softer hit bends it less. The bar does not bend.
- The rattle is a noise high over the lid. It stops at once at the time that the figures give, and the lid rings on. Half of the setting is half of it. A soft hit has none, and a pipe has none.
- The chain goes on for its length and is then over. Its later links are further apart.
- The shimmer of the sheet is louder a fifth of a second after the hit than at the hit, and dies with the sheet. A hit half as hard has a quarter of it.
- Letting a key go does nothing. A cut stops the piece in 10 ms with no click, and the cut of another note does not. "All notes off" stops every piece and the chain.
- The volume of a note and its pan work while the piece rings. The next hit is in the middle again.
- Each level setting silences its pieces and no others. The tick has the level of the plate.
- The pieces of a new kit are about as loud as each other, and none goes over full level.
- Every preset plays all twelve pieces. The presets differ in how long they ring.

The test of every module at every sample rate with its settings at either end covers the kit too.

### Not built

- Cymbals and gongs as they are: their overtones feed each other [27].
- A model of each piece from its shape and its metal. The overtones of each piece are a table.
- Where a piece is hit. Each table has the levels of one place.
- A setting for each piece of what the four last settings do to it.
- More than 14 overtones to a piece. Real scrap metal has hundreds, so a piece of this kit can sound cleaner than scrap.
- A pitch setting for the chain.
- A measured anvil, brake drum, oil barrel or sheet: none was found.

## 4. The FM drum, the Electronic drum and the Kick

Asked for on 2026-12-25: "build the three suggested drum synths before doing the build/release".

### What the three share

- **One voice to a module.** The suggestion for the FM drum was "a kit, or one voice". It is one voice: a kit of FM drums with eight knobs to a drum is 80 knobs, and one drum with a track of its own is what the Electronic drum and the Kick are too. A kit is several modules.
- **The note says how high the drum is.** "Pitch" is in semitones from the note, as the style guide has it for the pitch of a whole module. So one module plays a row of toms, a tuned zap or a bass line.
- **"Bend" and "bend time"** are how far over its pitch a drum starts, in semitones, and how long it takes to come down. The EDM Bass has the same two under "bend from" and "bend time". Under 0 the drum starts low and comes up, in the FM drum and the Electronic drum.
- **A new hit takes over.** The hit before fades out in 4 ms under the new one. Nothing is added up, as it is in the Metal drums: these are oscillators and not pieces that ring.
- A hit that is played harder is louder. A cut, a pan and a volume of a note work as in every source. Each hit starts its noise from the same place, so every hit is the same.
- A time is how long the change takes: after a decay of 100 ms a drum is all but gone (1 % is left).

### FM drum (`crates/noot-modules/src/fm_drum/v1/mod.rs`, kind `noot.fm_drum`)

Two sine waves. The second bends the phase of the first by up to one turn of the wave ("fm" all the way up), and that depth dies over "fm decay". The second wave is "fm ratio" times as high as the first, at every moment of the bend. It bends itself by up to half a turn ("fm feedback"), from the mean of its last two values, which keeps it steady. A white noise with a level and a decay of its own is added. The eight knobs of the EFM kick [9][P] are the model: pitch, decay, ramp, ramp decay, mod, mod frequency, mod decay, mod feedback.

| Setting | Range | New module |
|---|---|---|
| pitch | -48 to 48 semitones | -24 |
| bend | -24 to 72 semitones | 24 |
| bend time | 5 to 2000 ms | 40 |
| decay | 10 to 4000 ms | 350 |
| fm | a share | 35 % |
| fm ratio | 0.25 to 16 x | 1.5 |
| fm decay | 5 to 4000 ms | 80 |
| fm feedback | a share | 0 |
| noise level | a share | 0 |
| noise decay | 10 to 4000 ms | 150 |
| volume | -60 to 6 dB | -9 |

Presets: Kick (a new module), Snare, Hat, Tom, Cowbell, Zap.

### Electronic drum (`crates/noot-modules/src/electronic_drum/v1/mod.rs`, kind `noot.electronic_drum`)

A triangle that starts at nothing, a white noise through a low-pass filter that rings a little, and a click. The three parts are those of the Simmons [11]. The bend moves the pitch of the triangle and the cutoff of the filter together (a choice: the noise then falls with the tone). The tone and the noise have a decay each, so that a snare can have a short tone under a longer noise. The filter takes most of a noise away, so the noise is given one and a half times the level of the tone to start with (a choice).

| Setting | Range | New module |
|---|---|---|
| pitch | -48 to 48 semitones | -12 |
| bend | -24 to 48 semitones | 12 |
| bend time | 5 to 2000 ms | 150 |
| tone level | a share | 80 % |
| tone decay | 10 to 4000 ms | 350 |
| noise level | a share | 25 % |
| noise decay | 10 to 4000 ms | 200 |
| noise cutoff | 200 to 16 000 Hz | 4000 |
| click level | a share | 40 % |
| volume | -60 to 6 dB | -9 |

Presets: Tom (a new module), Low tom, Snare, Kick, Zap, Rim.

### Kick (`crates/noot-modules/src/kick/v1/mod.rs`, kind `noot.kick`)

A sine that starts "bend" semitones over its tail and comes down in "bend time". The tail is the note, moved by "pitch": two octaves under the key in a new module, as in the EDM Bass. The tail has two parts. One dies over "decay", whatever the key does. The other is as loud as "sustain" says: it stays while the key is held and dies over "release" once the key goes up. So with sustain at nothing it is a kick as a drum has it, and a short press of a key plays all of it. With sustain up it is a bass note for as long as the key is held, which is how the hard dance styles play their kick. The drive pushes the sine by up to 36 dB into a soft ceiling (the soft clip of the DSP crate, which keeps false tones down without oversampling, so the module is not late). A low-pass filter comes after the drive. The click is added after the filter, so the drive and the filter do not change it.

| Setting | Range | New module |
|---|---|---|
| pitch | -48 to 24 semitones | -24 |
| bend | 0 to 72 semitones | 36 |
| bend time | 5 to 1000 ms | 60 |
| decay | 20 to 5000 ms | 450 |
| sustain | a share | 0 |
| release | 5 to 1000 ms | 100 |
| click level | a share | 30 % |
| drive | a share | 25 % |
| cutoff | 100 to 20 000 Hz | 6000 |
| volume | -60 to 6 dB | -9 |

Presets: Round (a new module), Hard, Long, Tight, Gabber.

The click of the Kick and of the Electronic drum is a tone of 3 kHz that is gone in 6 ms (a choice).

### Tests

27 tests in `crates/noot-modules/tests/modules.rs`, under "Kick", "Electronic drum" and "FM drum": 10, 8 and 9. Each setting has a test that shows what it does. Each module has a test that a new hit takes over without a click, and a test that plays every preset. The tests of every source and of every sample rate cover the three too.

### Not built

- A kit of several FM drums or electronic drums in one module.
- A filter in the FM drum, and a choice of wave for its two waves.
- A choice of filter for the noise of the Electronic drum. A hat needs a noise with its low end taken away, which a low-pass filter does not give: the FM drum has the hat.
- Oversampling in the FM drum. A high drum with much FM has false tones, as the hardware of this kind has.
- A glide from one kick to the next.

## Sources

- [1] https://dafx14.fau.de/papers/dafx14_kurt_james_werner_a_physically_informed,_ci.pdf
- [2] https://www.soundonsound.com/techniques/practical-bass-drum-synthesis
- [3] https://raw.githubusercontent.com/pichenettes/eurorack/master/plaits/dsp/drums/synthetic_bass_drum.h
- [4] https://raw.githubusercontent.com/pichenettes/eurorack/master/plaits/dsp/drums/analog_snare_drum.h
- [5] https://speech.di.uoa.gr/ICMC-SMC-2014/images/VOL_2/1453.pdf
- [6] https://www.soundonsound.com/techniques/practical-cymbal-synthesis
- [7] https://noiseengineering.us/blogs/loquelic-literitas-the-blog/percussion-synthesis-part-3-the-sound-of-one-synth-clapping/
- [8] https://www.kvraudio.com/forum/viewtopic.php?p=8606994
- [9] https://www.manualsdir.com/manuals/657170/elektron-machinedrum.html?page=100
- [10] https://web.eecs.umich.edu/%7Efessler/course/100/misc/chowning-73-tso.pdf
- [11] https://en.wikipedia.org/wiki/Simmons_SDS-V
- [12] https://www.nordkeyboards.com/wt/documents/145/Nord%20Drum%202%20English%20User%20Manual%20v3.0x%20Edition%20F.pdf
- [13] https://raw.githubusercontent.com/pichenettes/eurorack/master/elements/dsp/resonator.cc
- [14] https://www.ableton.com/en/manual/live-instrument-reference/
- [15] https://www.manualsdir.com/manuals/657170/elektron-machinedrum.html?page=105
- [16] https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruit%20Kick.htm
- [17] https://www.perfectcircuit.com/signal/modular-synthesizer-filter-pinging
- [18] https://users.soe.ucsc.edu/~karplus/papers/digitar.pdf
- [19] https://www.ableton.com/en/live-manual/12/max-for-live-devices/
- [20] https://www.bitwig.com/userguide/latest/kick
- [21] https://docs.reasonstudios.com/reason14/kong-drum-designer
- [22] https://www.warmplace.ru/soft/sunvox/manual.php
- [23] https://tutorials.renoise.com/wiki/Instruments
- [24] https://www.soundonsound.com/techniques/synthesizing-cowbells-claves
- [25] https://www.soundonsound.com/reviews/clavia-nord-drum
- [26] https://forum.renoise.com/t/why-are-drum-synth-vsti-so-sparse-and-lackluster/61485
- [27] https://ccrma.stanford.edu/~bilbao/booktop/node173.html
- [28] https://www.cs.ubc.ca/labs/lci/papers/docs2000/pai-KlaPai00.pdf
- [29] https://www.mcgill.ca/mpcl/files/mpcl/mcadams_2004_jasa_0.pdf
- [30] https://www.ntnu.edu/documents/1001201110/1266017954/DAFx-15_submission_22.pdf/ec8b7957-7a7f-44f8-a2b2-4e61c92f921f
- [31] https://en.wikipedia.org/wiki/Euler%E2%80%93Bernoulli_beam_theory
- [32] https://csound.com/manual/misc/modalfreq/
- [33] https://www.phys.unsw.edu.au/music/people/publications/Rossingetal1983.pdf
- [34] https://www.phys.unsw.edu.au/music/people/publications/Leggeetal1989.pdf
- [35] https://en.wikipedia.org/wiki/Sizzle_cymbal
- [36] https://ansyshelp.ansys.com/public/views/secured/corp/v261/en/lsdyna_vm/vm-lsdyna-solve-051.html
- [37] https://raw.githubusercontent.com/thestk/stk/master/src/Shakers.cpp
- [38] https://www.hibberts.co.uk/tubular-bells/
- [39] https://arxiv.org/pdf/2610.29194
