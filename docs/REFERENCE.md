# Reference

This page is written by the program from its own lists, so it is never out of step with it: `WRITE_REFERENCE=1 cargo test -p noot-app --test reference` writes it again. For how to use the program, see the [manual](MANUAL.md).

- [Modules](#modules): every module that comes with the program, by the group it is listed in under "+ Add module", with its settings and the effects it adds to the effect column.
- [Effects for every module](#effects-for-every-module)
- [Commands and keys](#commands-and-keys)

## Modules

### Synths

#### Simple synth

Two oscillators into a low-pass filter, with one envelope for the volume and one for the filter. For basses, leads and pads.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| wave 1 | saw, square, triangle, sine | The shape of the first oscillator's wave. |
| wave 2 | saw, square, triangle, sine | The shape of the second oscillator's wave. |
| pitch 2 | -24 semitones to +24 semitones | How far the second oscillator is tuned from the first, in semitones. |
| fine 2 | -100 cents to +100 cents | Tunes the second oscillator a little more, in cents. A few cents make the sound thicker. |
| mix | 0 % to 100 % | The balance of the two oscillators: 0 is only the first, 1 only the second. |
| cutoff | 20 Hz to 20.00 kHz | Where the filter starts to take the high end away. |
| resonance | 0 % to 100 % | How much the filter rings at its cutoff. |
| filter env | -5.00 octaves to +5.00 octaves | How far the filter envelope moves the cutoff, in octaves. Below 0 it moves it down. |
| attack | 0.5 ms to 5.00 s | How long a note takes to reach full volume. |
| decay | 1.0 ms to 5.00 s | How long it then takes to fall to the sustain level. |
| sustain | 0 % to 100 % | The level a held note settles at. |
| release | 1.0 ms to 10.00 s | How long a note takes to die away after its key is let go. |
| filter attack | 0.5 ms to 5.00 s | How long the filter envelope takes to reach its top. |
| filter decay | 1.0 ms to 5.00 s | How long the filter envelope then takes to fall to its sustain level. |
| filter sustain | 0 % to 100 % | Where the filter envelope settles while a note is held. |
| filter release | 1.0 ms to 10.00 s | How long the filter envelope takes to fall back after the key is let go. |
| glide | 0.0 ms to 2.00 s | How long the pitch takes to slide from one note to the next. 0 is no slide. |
| volume | -inf dB to +6.0 dB | How loud the module is. |
| octave | -3, -2, -1, 0, +1, +2, +3 | Moves the whole synth up or down by whole octaves. |

#### Plucked string

A string that is plucked. The sound is worked out from a model of the string as it plays, not from a recording. For guitars, harps, basses and the sounds in between. A note that is played harder is brighter as well as louder. Several notes can ring at once.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| pluck at | 2 % to 50 % | Where along the string it is plucked: 0.5 is the middle, which gives a round and hollow sound, and near 0 is by its end, which gives a thin and bright one. It is read when a note starts. |
| pick | 0 % to 100 % | What plucks the string: from 0, the soft pad of a finger, to 1, a hard pick. It is read when a note starts. |
| ring | 100 ms to 20.00 s | How long a note rings before it dies away, at middle C. A higher note rings for less time and a lower one for more. |
| damping | 0 % to 100 % | How quickly the brightness of a note dies away. It is read when a note starts. |
| stiffness | 0 % to 100 % | How stiff the string is. A stiff string has overtones that are sharp, and sounds more like a piano wire or a metal bar. It is read when a note starts. |
| body | 0 % to 100 % | The ring of the box the string is fixed to. At 0 there is no box. The further it is turned up, the larger the box and the lower it rings. |
| key up | rings on, damps | What letting go of the key does: it damps the string, as a hand does, or the string rings on to its end. |
| volume | -inf dB to +6.0 dB | How loud the module is. |

#### Tuned percussion

Bars, plates, tubes, kettledrums and steelpans that are hit with a mallet. The sound is worked out from a model, not from a recording: each instrument is the set of overtones it has and the time each of them rings. A note that is played harder is brighter as well as louder. Several notes can ring at once. With the timpani, each note is a kettledrum that is tuned to it, and it sounds an octave under its key. A second stroke on a drum that still rings adds to its ring, so notes that follow each other fast make a roll. Such a stroke meets the skin a few thousandths of a second late, by chance, as the hands of a player do. With the steelpan, the octave and the twelfth of a note grow for a moment after the stroke, and more so in a note that is played hard. With "roll" on, every note is a roll: it is struck again and again while its key is down, and the roll comes in and fades by settings of its own.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| type | marimba, xylophone, vibraphone, glockenspiel, celesta, tubular bells, timpani, steelpan | The instrument: marimba, xylophone, vibraphone, glockenspiel, celesta, tubular bells, timpani or steelpan. |
| mallet | 0 % to 100 % | How hard the mallet is. A soft one gives a dark and round sound. A hard one gives a bright sound with a click at its start. It is read when a note starts. |
| strike at | 0 % to 100 % | Where the bar is struck: 0 is its middle and 1 is its end. Some overtones do not move in the middle of a bar, so a bar struck there has a plainer sound. The skin of a kettledrum is struck about three quarters of the way out, where the note is clearest. In its middle there is a dull thump with almost no note. A note of a steelpan has the most of the note itself in its middle, and the most of its overtones at its edge. It is read when a note starts. |
| ring | 0.2 x to 4.0 x | How long a note rings, as so many times what is usual for the instrument. A higher note rings for less time than a lower one. It is read when a note starts. |
| tube | 0 % to 100 % | How much is heard of the tube under the bar. The tube sounds the note itself: with more of it the note is louder and fuller, and dies away a little sooner. For the timpani it is the sub-bass: a tone an octave under the note, which gives the drum weight. At 0 there is none. For the steelpan it is how much the notes beside a note on the pan ring with it: the fourth and the fifth above it. It is read when a note starts. |
| motor rate | 0.500 Hz to 12.00 Hz | The motor of the vibraphone: how many times a second its discs turn. The other instruments have no motor. |
| motor | 0 % to 100 % | The motor of the vibraphone: how deep the slow wobble is that its turning discs give. At 0 the motor is off. |
| key up | rings on, damps | What letting go of the key does: the note rings on, or it is damped, as by the pedal of a vibraphone or by a hand on the skin of a kettledrum. |
| volume | -inf dB to +6.0 dB | How loud the module is. |
| roll | off, on | With this on, a note is a roll: after its own stroke, the note is struck again and again for as long as the key is down, and for a while after. Each stroke adds to what still rings. |
| roll step | 10 ms to 2.00 s | The time from one stroke of a roll to the next. A new module holds it in beats, so that a roll keeps to the tempo. |
| roll attack | 1.0 ms to 30.00 s | How long the roll takes to come in after the stroke of the note. The strokes of the roll start with no strength and get as strong as the note was played. A weaker stroke is softer as well as quieter. |
| roll decay | 1.0 ms to 30.00 s | How long the roll then takes to fall to the strength that "roll sustain" sets. |
| roll sustain | 0 % to 100 % | How strong the strokes of the roll stay while the key is down, as a share of how hard the note was played. |
| roll release | 1.0 ms to 30.00 s | How long the roll takes to fade once the key is up. Its strokes get weaker until there are none. With "key up" at "damps", the note is damped when the roll has ended. |

#### Piano

A grand piano. The sound is worked out from a model as it plays, not from recordings: a felt hammer is thrown at one, two or three stiff strings, and the strings move a bridge and a board. A note that is played harder is brighter as well as louder. A key that is struck again while it rings goes on from where its strings are. A note dies away fast at first and then slowly, as on a piano. Its figures were measured on recordings of single notes of a grand piano. Up to 32 notes ring at once.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| hardness | 0 % to 100 % | How hard the felt of the hammers is. 0.5 is as it was measured. Lower is a softer felt, which gives a rounder and darker sound, and higher a harder one, which gives a brighter one. It is read when a note starts. |
| unison | 0.0 x to 8.0 x | How far apart the strings of one key are tuned. 1 is as on a piano that was tuned well. At 0 they are the same, and a note dies away sooner and with no slow beat. Towards 8 the piano is more and more out of tune with itself, as in a bar. It is read when a note starts. |
| stretch | 0.0 x to 2.0 x | How far the tuning is stretched. The overtones of a piano string are sharp. So a piano is tuned a little low in the bass and a little high in the treble, to be in tune with itself. 1 is as it was measured, and 0 is equal temperament, which fits better with other instruments on low and high notes. It is read when a note starts. |
| ring | 0.2 x to 4.0 x | How long the notes ring: 1 is as it was measured. It is read when a note starts. |
| pedal | up, down | The right pedal. With it down the dampers are off all the strings: a note rings on when its key is let go, and the other strings sing along. The sustain pedal of a MIDI keyboard can move it: right click the name of this switch for MIDI learn. |
| resonance | 0 % to 100 % | How loud the other strings sing along when the pedal is down. |
| body | 0 % to 100 % | How much the wooden board rings with the strings. |
| knock | 0 % to 100 % | How loud the knock of a hammer is. It is heard most on the highest keys. |
| width | 0 % to 100 % | How far the low keys are to the left and the high keys to the right, as they are for the player. At 0 every key is in the middle. |
| volume | -inf dB to +6.0 dB | How loud the module is. |
| sing | 0 % to 100 % | How long the overtones of a note ring on after the blow. 0.5 is as it was measured. Lower, the note is bright for a moment and then dull, more like a plucked string. Higher, it stays bright for longer. The first tone of a note rings as long at any setting. It is read when a note starts. |
| lid | 0 % to 100 % | How much of the high tones comes out of the piano, as with a lid that is more or less open. 0.5 is as it was measured. Lower is duller and higher is brighter. It does not change how the hammer strikes: that is the hardness. It is read when a note starts. |

#### Bowed strings

A violin, a viola, a cello or a double bass. The sound is worked out from a model as it plays, not from recordings: a bow holds a string and lets it slip, once in each turn of the string, and the string moves the body of the instrument. A note that is played harder is bowed faster and pressed harder, which is louder and brighter. A note at the pitch of the lowest string is played on the open string, and every other note with a finger, which shakes (vibrato). In the effect column of a pattern, G makes a note slide from the note before it, on the same string and with no new stroke of the bow. The bodies and the strings were set by figures against recordings of single notes of real instruments. Up to 8 notes sound at once.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| instrument | violin, viola, cello, double bass | Which instrument it is. Each has its own four strings, its own body and its own range. |
| play | bowed, plucked | Bowed, or plucked with a finger (pizzicato). It is read when a note starts. |
| pressure | 0 % to 100 % | How hard the bow presses on the string. Lower, the tone is rounder and softer at its edge. Higher, it is brighter and harder, and near the top a few cents flat, as it is on a real string. |
| position | 0 % to 100 % | Where the bow is on the string. 0 is far from the bridge, over the fingerboard, where it presses lightly: soft and round. 1 is close to the bridge, where it presses harder: louder, bright and glassy. It is read when a note starts. |
| attack | 5.0 ms to 500 ms | How long a note takes to swell to its full sound at the start, and to follow a change of its volume. |
| vibrato | 0 % to 100 % | How far the finger shakes the pitch. An open string does not shake. |
| vibrato rate | 3 Hz to 9 Hz | How fast the finger shakes. |
| vibrato delay | 0.0 ms to 1.00 s | How long a note sounds before the finger starts to shake. |
| legato | off, on | On: one note at a time. A note that starts while another is held takes over its string and its bow, and slides to its own pitch. It is read when a note starts. |
| glide | 5.0 ms to 1.00 s | How long a slide takes, by legato or by the effect G. |
| noise | 0 % to 100 % | How uneven the hair of the bow is: the hiss under the tone. |
| volume | -inf dB to +6.0 dB | How loud the module is. |
| player | 0 % to 100 % | How far the player is from a machine. A hand cannot keep anything fully still. The speed and the weight of the bow wander a little, and the pitch is never exact. The finger does not shake at one fixed speed and depth, and no two strokes start the same way. At 0 every note is played exactly alike. |

| Effect | Name | What it does, and what its number means |
|---|---|---|
| `G` | Slide | The pitch slides to this note from the note before, on the same string and with no new stroke of the bow |

#### Woodwind

A flute, a piccolo, an oboe, a cor anglais, a clarinet, a bass clarinet or a bassoon. The sound is worked out as it plays, not from recordings: each instrument is the set of overtones that were measured for it at each loudness. A note that is played louder is brighter as well as louder, and the volume of a note can change while it sounds. Several notes can sound at once.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| instrument | flute, piccolo, oboe, cor anglais, clarinet, bass clarinet, bassoon | Which instrument it is. Each has its own tone, its own noise of air and its own way to start a note. |
| tongue | 0 % to 100 % | How hard the tongue starts a note. Lower, the note swells in. Higher, it starts at once, with a small push and a puff of air. It is read when a note starts. |
| brightness | 0 % to 100 % | How bright the tone is. In the middle it is as it was measured. |
| air | 0 % to 100 % | How much of the noise of the air is heard. A flute has the most. |
| vibrato | 0 % to 100 % | How far the pitch and the breath shake. |
| vibrato rate | 3 Hz to 9 Hz | How fast they shake. |
| vibrato delay | 0.0 ms to 1.00 s | How long a note sounds before the shake starts. |
| slur | off, on | Switched on, a note that starts while the note before is still held takes it over: the pitch moves to the new note with no new start. That plays the two notes in one breath. |
| glide | 5.0 ms to 1.00 s | How long the pitch takes to get to the new note in a slur and in a slide. |
| player | 0 % to 100 % | How much the pitch and the breath wander, as they do with a player, and how much each note is different from the last. At 0 every note is the same and stays still. |
| volume | -inf dB to +6.0 dB | How loud the module is. |

| Effect | Name | What it does, and what its number means |
|---|---|---|
| `G` | Slide | The pitch moves to this note from the note before, in one breath and with no new start |

#### Brass

A trumpet, a French horn, a trombone or a tuba. The sound is worked out as it plays, not from recordings: each instrument is the set of overtones that were measured for it at each loudness. A soft note is round and close to a pure tone. A loud note has the hard, bright edge of brass. The volume of a note can change while it sounds, and the tone changes with it. Several notes can sound at once.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| instrument | trumpet, French horn, trombone, tuba | Which instrument it is. Each has its own tone and its own way to start a note. |
| tongue | 0 % to 100 % | How hard the tongue starts a note. Lower, the note swells in. Higher, it starts at once, with a small push. It is read when a note starts. |
| brightness | 0 % to 100 % | How bright the tone is. In the middle it is as it was measured. Higher, a loud note has more edge. |
| air | 0 % to 100 % | How much of the noise of the air is heard. Brass has little. |
| vibrato | 0 % to 100 % | How far the pitch and the breath shake. |
| vibrato rate | 3 Hz to 9 Hz | How fast they shake. |
| vibrato delay | 0.0 ms to 1.00 s | How long a note sounds before the shake starts. |
| slur | off, on | Switched on, a note that starts while the note before is still held takes it over: the pitch moves to the new note with no new start. That plays the two notes in one breath. |
| glide | 5.0 ms to 1.00 s | How long the pitch takes to get to the new note in a slur and in a slide. |
| player | 0 % to 100 % | How much the pitch and the breath wander, as they do with a player, and how much each note is different from the last. At 0 every note is the same and stays still. |
| volume | -inf dB to +6.0 dB | How loud the module is. |

| Effect | Name | What it does, and what its number means |
|---|---|---|
| `G` | Slide | The pitch moves to this note from the note before, in one breath and with no new start |

#### Acid synth

One oscillator into a low-pass filter with a strong resonance, for the squelching bass lines of acid house. It plays one note at a time. In the effect column of a pattern, G makes a note slide: the pitch glides to it from the note before, and the note is not struck again. A makes a note accented: it is louder, and the filter opens further and shuts faster. Accents that come close together build on each other.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| wave | saw, square | The shape of the wave: a saw, or a square, which is more hollow. |
| pitch | -12 semitones to +12 semitones | How far every note is moved up or down, in semitones. |
| cutoff | 40 Hz to 8.00 kHz | Where the filter starts to take the high end away, before the envelope opens it. |
| resonance | 0 % to 100 % | How much the filter rings at its cutoff. All the way up it rings by itself. |
| envelope | 0 % to 100 % | How far the envelope opens the filter at the start of each note. |
| decay | 100 ms to 3.00 s | How long the filter takes to shut again after the start of a note. An accented note shuts it fast, whatever this is. |
| accent | 0 % to 100 % | How much an accented note stands out: how much louder it is, and how much further it opens the filter. |
| volume | -inf dB to +6.0 dB | How loud the module is. |

| Effect | Name | What it does, and what its number means |
|---|---|---|
| `G` | Slide | The pitch glides to this note from the note before, and the note is not struck again. With a number that is not 00, the note is accented as well |
| `A` | Accent | The note is louder, and the filter opens further and shuts faster. With a number that is not 00, the note slides as well |

#### FM synth

Four sine waves, called operators, that bend each other's pitch very fast (FM synthesis). An operator is either heard, or it bends another: the arrangement says which, and the full view draws it. The more an operator is bent, the brighter and harder its tone. Ratios that are whole numbers give tones in tune with the note. Others give bells and metal. For electric pianos, bells, hard basses and brass.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| arrangement | chain of four, two into a chain, a chain and one, three into one, two pairs, one into three, a pair and two, side by side | How the four operators are joined: from one chain, where each bends the next and only the first is heard, to all four heard side by side. |
| feedback | 0 % to 100 % | How far the fourth operator bends itself. It makes its tone harsher, and at the top it is noise. |
| velocity | 0 % to 100 % | How much a note that is played harder is brighter: how far the volume of a note changes the bending. At 0 a soft note is only quieter. |
| volume | -inf dB to +6.0 dB | How loud the module is. |
| ratio 1 | 0.5, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, fixed | The pitch of this operator: so many times the pitch of the note, or fixed, which is the fixed pitch below whatever the note. |
| fine 1 | 0 % to 99 % | Added to the ratio, for a ratio that is not a whole number: with 0.5 here, ratio 3 is 3.5 times the pitch of the note. |
| fixed 1 | 1 Hz to 8.00 kHz | The pitch of this operator when its ratio is set to fixed. |
| level 1 | 0 % to 100 % | How loud this operator is if it is heard, or how far it bends the operators it feeds if it is not. |
| attack 1 | 0.5 ms to 5.00 s | How long this operator takes to reach its level. |
| decay 1 | 1.0 ms to 10.00 s | How long it takes to fall from there to its sustain. |
| sustain 1 | 0 % to 100 % | The part of its level it stays at while the key is held. |
| release 1 | 1.0 ms to 10.00 s | How long it takes to die away after the key is let go. |
| ratio 2 | 0.5, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, fixed | The pitch of this operator: so many times the pitch of the note, or fixed, which is the fixed pitch below whatever the note. |
| fine 2 | 0 % to 99 % | Added to the ratio, for a ratio that is not a whole number: with 0.5 here, ratio 3 is 3.5 times the pitch of the note. |
| fixed 2 | 1 Hz to 8.00 kHz | The pitch of this operator when its ratio is set to fixed. |
| level 2 | 0 % to 100 % | How loud this operator is if it is heard, or how far it bends the operators it feeds if it is not. |
| attack 2 | 0.5 ms to 5.00 s | How long this operator takes to reach its level. |
| decay 2 | 1.0 ms to 10.00 s | How long it takes to fall from there to its sustain. |
| sustain 2 | 0 % to 100 % | The part of its level it stays at while the key is held. |
| release 2 | 1.0 ms to 10.00 s | How long it takes to die away after the key is let go. |
| ratio 3 | 0.5, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, fixed | The pitch of this operator: so many times the pitch of the note, or fixed, which is the fixed pitch below whatever the note. |
| fine 3 | 0 % to 99 % | Added to the ratio, for a ratio that is not a whole number: with 0.5 here, ratio 3 is 3.5 times the pitch of the note. |
| fixed 3 | 1 Hz to 8.00 kHz | The pitch of this operator when its ratio is set to fixed. |
| level 3 | 0 % to 100 % | How loud this operator is if it is heard, or how far it bends the operators it feeds if it is not. |
| attack 3 | 0.5 ms to 5.00 s | How long this operator takes to reach its level. |
| decay 3 | 1.0 ms to 10.00 s | How long it takes to fall from there to its sustain. |
| sustain 3 | 0 % to 100 % | The part of its level it stays at while the key is held. |
| release 3 | 1.0 ms to 10.00 s | How long it takes to die away after the key is let go. |
| ratio 4 | 0.5, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, fixed | The pitch of this operator: so many times the pitch of the note, or fixed, which is the fixed pitch below whatever the note. |
| fine 4 | 0 % to 99 % | Added to the ratio, for a ratio that is not a whole number: with 0.5 here, ratio 3 is 3.5 times the pitch of the note. |
| fixed 4 | 1 Hz to 8.00 kHz | The pitch of this operator when its ratio is set to fixed. |
| level 4 | 0 % to 100 % | How loud this operator is if it is heard, or how far it bends the operators it feeds if it is not. |
| attack 4 | 0.5 ms to 5.00 s | How long this operator takes to reach its level. |
| decay 4 | 1.0 ms to 10.00 s | How long it takes to fall from there to its sustain. |
| sustain 4 | 0 % to 100 % | The part of its level it stays at while the key is held. |
| release 4 | 1.0 ms to 10.00 s | How long it takes to die away after the key is let go. |

#### Wavetable synth

The tone is one turn of a wave, read from a table of wave shapes. The position moves through the table, and the wave changes smoothly from one shape to the next: move it with its envelope, a modulator or a pattern. A table can be cut from a sound file: load the file into the sample slot and set the table to "sample". The file is cut into shapes of 2048 frames each.

Inputs: none. Outputs: out. One sample slot.

| Setting | Values | What it does |
|---|---|---|
| table | basic shapes, pulse width, overtones, formants, soft to bright, metal, sample | The table of wave shapes: one of those that come with the program, or the one cut from the sample. |
| position | 0 % to 100 % | Where in the table the wave is read: 0 is the first shape and 1 the last. |
| position env | -100 % to 100 % | How far the position envelope moves the position. Below 0 it moves it back. |
| position attack | 0.5 ms to 5.00 s | How long the position envelope takes to reach its top. |
| position decay | 1.0 ms to 5.00 s | How long the position envelope then takes to fall to its sustain level. |
| position sustain | 0 % to 100 % | Where the position envelope settles while a note is held. |
| position release | 1.0 ms to 10.00 s | How long the position envelope takes to fall back after the key is let go. |
| copies | 1, 2, 3, 4, 5, 6, 7 | How many copies of the tone play at once, a little out of tune with each other. |
| detune | 0.0 cents to 100.0 cents | How far out of tune the copies are: the lowest is this far below the note and the highest this far above. |
| spread | 0 % to 100 % | How far the copies are spread between left and right. |
| cutoff | 20 Hz to 20.00 kHz | Where the filter starts to take the high end away. |
| resonance | 0 % to 100 % | How much the filter rings at its cutoff. |
| filter env | -5.00 octaves to +5.00 octaves | How far the filter envelope moves the cutoff, in octaves. Below 0 it moves it down. |
| attack | 0.5 ms to 5.00 s | How long a note takes to reach full volume. |
| decay | 1.0 ms to 5.00 s | How long it then takes to fall to the sustain level. |
| sustain | 0 % to 100 % | The level a held note settles at. |
| release | 1.0 ms to 10.00 s | How long a note takes to die away after its key is let go. |
| filter attack | 0.5 ms to 5.00 s | How long the filter envelope takes to reach its top. |
| filter decay | 1.0 ms to 5.00 s | How long the filter envelope then takes to fall to its sustain level. |
| filter sustain | 0 % to 100 % | Where the filter envelope settles while a note is held. |
| filter release | 1.0 ms to 10.00 s | How long the filter envelope takes to fall back after the key is let go. |
| volume | -inf dB to +6.0 dB | How loud the module is. |

#### Organ

A tonewheel organ. Nine drawbars each add a plain tone at a pitch of its own, and how far each is pulled out makes the sound. Every key that is held sounds, as loud at the end as at the start. A turning speaker makes the sound move.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| 16' | 0.0 of 8 to 8.0 of 8 | The drawbar an octave below the note. 8 is all the way out, and 0 is off. |
| 5 1/3' | 0.0 of 8 to 8.0 of 8 | The drawbar a fifth above the note. |
| 8' | 0.0 of 8 to 8.0 of 8 | The drawbar of the note itself. |
| 4' | 0.0 of 8 to 8.0 of 8 | The drawbar an octave above the note. |
| 2 2/3' | 0.0 of 8 to 8.0 of 8 | The drawbar an octave and a fifth above the note. |
| 2' | 0.0 of 8 to 8.0 of 8 | The drawbar two octaves above the note. |
| 1 3/5' | 0.0 of 8 to 8.0 of 8 | The drawbar two octaves and a third above the note. |
| 1 1/3' | 0.0 of 8 to 8.0 of 8 | The drawbar two octaves and a fifth above the note. |
| 1' | 0.0 of 8 to 8.0 of 8 | The drawbar three octaves above the note. |
| click | 0 % to 100 % | How loud the click is as a key goes down. |
| percussion | 0 % to 100 % | How loud the percussion is: a tone that is struck and dies away, only on the first key of a run. Let go of every key to hear it again. |
| percussion pitch | second, third | The percussion tone is the second overtone of the note, an octave up, or the third, an octave and a fifth up. |
| percussion decay | 50 ms to 2.00 s | How long the percussion tone takes to die away. |
| speaker | off, slow, fast | The turning speaker: off, slow or fast. It takes a moment to speed up and to slow down. With it on, the speaker places the sound and not the pan of a note. |
| volume | -inf dB to +6.0 dB | How loud it is. |

#### Chip synth

The sound of the chips in old home computers and game machines: a pulse wave, a triangle wave or noise. It has one voice. Notes that are held together take turns, so fast that they are heard as a chord. Use one chip synth for each line of the music, as each channel of a chip played one.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| wave | pulse, triangle, noise | A pulse wave, a triangle wave or noise. The pitch of a note sets how fine the noise is. |
| width | 5 % to 95 % | How much of each turn the pulse is up. Half is a square wave, and a narrow pulse is thin and nasal. |
| sweep | -90 % to 90 % | How far the width moves as a note plays. |
| sweep time | 10 ms to 5.00 s | How long the width takes to move that far. |
| arpeggio | 5 Hz to 120 Hz | How many times a second the notes that are held together take turns. |
| bend | -48 semitones to +48 semitones | How far from its pitch a note starts. Up high and coming down fast makes drums and lasers. |
| bend time | 5.0 ms to 2.00 s | How long a note takes to reach its pitch. |
| vibrato | 0.0 semitones to 2.0 semitones | How far the pitch wavers each way. |
| vibrato rate | 1 Hz to 20 Hz | How fast the pitch wavers. |
| attack | 0.1 ms to 2.00 s | How long a note takes to reach full level. |
| decay | 1.0 ms to 5.00 s | How long a note takes to fall to its sustain level. |
| sustain | 0 % to 100 % | The level a note holds at while its key is down. |
| release | 1.0 ms to 5.00 s | How long a note takes to die away after its key is let go. |
| rough | off, on | As on the machines: the volume and the triangle move in sixteen steps, and no edge is rounded. |
| volume | -inf dB to +6.0 dB | How loud it is. |

#### Noise source

Noise through a filter: for sweeps, risers and wind, and for feeding effects. White noise is as loud at every pitch. Pink noise is as loud in every octave, so it is darker. Crackle is single clicks. It has no pitch: every note sounds the same.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| type | white, pink, crackle | White noise, pink noise or crackle. |
| density | 0 % to 100 % | For crackle: how many clicks there are, from a few in a second to a steady hiss. |
| filter | low pass, band pass, high pass | What the filter lets through: what is below the cutoff, around it or above it. |
| cutoff | 20 Hz to 20.00 kHz | Where the filter cuts. Move it for a sweep. |
| resonance | 0 % to 100 % | How much the filter rings at the cutoff. |
| sounds | while held, all the time | It sounds while a note is held, or all the time. |
| attack | 0.1 ms to 5.00 s | While held: how long the noise takes to come in. |
| release | 1.0 ms to 10.00 s | While held: how long the noise takes to die away after the last key is let go. |
| volume | -inf dB to +6.0 dB | How loud it is. |

#### Drone

A sound that is held for a long time and changes slowly, for dark and uneasy music. A note is eight tones. Each tone is two sines a little apart, so it swells and fades by itself. Under them is a low tone, and over them is noise at the pitches of the tones. Four settings steer all of it: tension, light, unrest and grit. Tension and light are a place on a map, and the sound moves about in the map by itself. Times are in beats, so they follow the tempo. Up to four notes sound at once. A song sounds the same each time it is played from the same place. While a pattern loops, the sound goes on changing.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| tension | 0 % to 100 % | Home on the map, across. It sets which tones a note is made of: from one note in octaves, through fifths, the overtones of the note, a minor chord, a chord with a tritone and a tight swarm, to the tones of a metal bar. With more tension, the eight tones swell at rates that are further apart. |
| light | 0 % to 100 % | Home on the map, up. At the bottom only the low tones are heard, and the filter is closed. Higher, the high tones come up and the filter opens. From 40 % a noise of air comes in at the pitches of the tones. |
| unrest | 0 % to 100 % | How much the tones move by themselves. At 0 nothing moves. Higher, the pitch of each tone drifts, up to half a semitone, its level swells, and it moves between left and right. The eight tones move at rates that are further apart. |
| grit | 0 % to 100 % | How torn the sound is. At 0 the tones are pure. Higher, each tone bends the next tone and itself, and the wave is folded. That adds overtones that are not in tune. |
| far tension | 0 % to 100 % | The second place on the map, across. Only the path "between" goes there. |
| far light | 0 % to 100 % | The second place on the map, up. |
| path | still, circle, wander, between | How the sound moves on the map by itself. Still: it stays at home. Circle: it goes round home. Wander: it moves round home with no pattern. Between: it stays near home or near the far place for a long time, and crosses at times that cannot be known. |
| reach | 0 % to 50 % | How far from home the sound goes by itself, as a share of the map. |
| cycle | 4.0 beats to 1024 beats | How many beats one turn of the path takes. With "wander" and "between" the sound has two new aims in that time. |
| travel | 0.25 beats to 256 beats | How many beats the sound takes to get there when tension, light, the far place, unrest or grit is changed while a note sounds. A step in a pattern is then a slow move. |
| beat | 0.001 Hz to 20.00 Hz | How far apart the two sines of a tone are, in Hz. That is how many times a second the tone swells. Under 1 Hz it is a slow swell, some Hz is a tremor, and over 15 Hz it is rough. |
| motion | 0.001 Hz to 2.00 Hz | How fast the drift and the swell of unrest move, in Hz. 0.025 Hz is one new aim in 40 seconds. |
| fade in | 0.25 beats to 256 beats | How many beats a note takes to come in. |
| fade out | 0.25 beats to 256 beats | How many beats a note takes to fade out when it ends. |
| glide | 0.25 beats to 256 beats | How many beats the pitch takes to get to the new note in a slide (effect G). |
| slide | 4.0 beats to 256 beats | With the slide direction down or up: how many beats the tones take to slide one octave. |
| slide direction | off, down, up | Down or up, all the tones slide with no end. A tone that leaves at one end comes back at the other, and it is silent there, so the slide never arrives. The tones are spread over four octaves. |
| width | 0 % to 100 % | How far the tones are spread between left and right. |
| volume | -inf dB to +6.0 dB | How loud the module is. |

| Effect | Name | What it does, and what its number means |
|---|---|---|
| `G` | Slide | The pitch moves to this note from the note before, over the beats of the glide setting |

#### Rave synth

The synth sounds of rave records: stabs, hoovers and the basses beside them. One key plays a whole chord, as a sampled chord does, so every chord has the same shape and the chords leave the key of the song. Each note of the chord is a saw, a pulse and a sub. With "sampled" on, the chord is a recording that was made at middle C: other keys play it faster or slower, and it has the rough edge of an early sampler. Drag the dot in the pad: up and down is the filter, and across bends the pitch of the notes that sound.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| saw | 0 % to 100 % | The level of the saw. |
| saw shape | plain, chopped | Plain is a saw. Chopped is the saw of the hoover: a pulse an octave up cuts two holes in each cycle, and "width" sets how wide they are. |
| pulse | 0 % to 100 % | The level of the pulse. |
| width | 5 % to 95 % | The width of the pulse, and of the holes in the chopped saw. 50 % is a square. |
| width move | 0 % to 100 % | How far a slow wave moves the width back and forth. This is the movement in a hoover. |
| width rate | 0.050 Hz to 20.00 Hz | How fast the width moves. |
| sub | 0 % to 100 % | The level of the sub: a square under each note. |
| sub octave | -1, -2 | How far under the note the sub is: one octave or two. |
| noise | 0 % to 100 % | The level of a hiss that goes through the filter with the notes. |
| chord | single note, octaves, fifth, minor, major, minor 7th, minor 9th, sus 4 | What one key plays. Octaves is the key with the octave under it and the octave over it. Minor has its root an octave down as well. The others are the notes of their names. |
| copies | 1, 2, 3, 4 | How many voices each note of the chord has. |
| detune | 0.0 cents to 100.0 cents | How far the outer voices of a note are from it, in cents. A few cents make the sound thick. 30 make a Reese bass. |
| bend from | -24 semitones to +24 semitones | Where a note starts, in semitones from its pitch. Under 0 it rises to the note, as a hoover does. |
| bend time | 1.0 ms to 4.00 s | How long a note takes to come to its pitch from where it started. |
| fall | -24 semitones to +24 semitones | Where the pitch goes after the key is let go, in semitones, while the note dies away. |
| glide | 0.0 ms to 2.00 s | How long the pitch takes to slide from one note to the next. 0 is no slide. |
| keys | many, one | Many keys at once, or one: a new note then takes the sound of the old one over, for leads and basses. |
| cutoff | 20 Hz to 20.00 kHz | Where the filter starts to take the high end away. In the pad this is bottom to top. |
| resonance | 0 % to 100 % | How much the filter rings at its cutoff. |
| filter env | -5.00 octaves to +5.00 octaves | How far the filter envelope moves the cutoff at the start of a note, in octaves. Below 0 it moves it down. |
| filter decay | 1.0 ms to 5.00 s | How long the filter envelope takes to fall. Half a second with a low cutoff is a stab. |
| filter sustain | 0 % to 100 % | Where the filter envelope settles while the key is held: 0 is at the cutoff, 1 is where it started. |
| low cut | 20 Hz to 2.00 kHz | Takes away what is below this, for a thin stab. |
| attack | 0.5 ms to 5.00 s | How long a note takes to reach full volume. |
| decay | 1.0 ms to 5.00 s | How long it then takes to fall to the sustain level. |
| sustain | 0 % to 100 % | The level a held note settles at. |
| release | 1.0 ms to 10.00 s | How long a note takes to die away after its key is let go. |
| sampled | off, on | On: the chord is a recording that was made at middle C. A lower key plays it slower, so its envelopes are longer and its filter is lower. A higher key plays it faster. |
| sample rate | 4.00 kHz to 48.00 kHz | The sample rate of that recording. Lower is rougher, and rings with tones of its own. |
| bits | 4 to 16 | The bits of that recording. Fewer bits add grain, most where the sound dies away. |
| chorus | 0 % to 100 % | How much chorus: a copy of the sound on each side that drifts against it. |
| chorus rate | 0.100 Hz to 10.00 Hz | How fast the chorus drifts. |
| bend | -12 semitones to +12 semitones | Bends the pitch of every note that sounds. In the pad this is left to right, with the middle in tune. |
| volume | -inf dB to +6.0 dB | How loud the module is. |

#### EDM Bass

A bass synth for dance music. It plays one note at a time, two octaves under its key, so the keys in the middle are bass notes. Its sound is two saws, two squares and an FM tone, through a filter and a drive, with a clean sub under them that goes round both. The wobble opens and shuts the filter in time with the song: this is the bass of dubstep. A long bend from a high note is a bass drop. The FM tone with a fast envelope is the donk of bounce records. Drag the dot in the pad: across is how fast the wobble is, and up is how far it goes.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| saw | 0 % to 100 % | The level of the two saws. |
| square | 0 % to 100 % | The level of the two squares. |
| detune | 0.0 cents to 50.0 cents | How far the two saws and the two squares are from the note, one above it and one under it, in cents. At 0 they are one. 30 is a Reese bass. |
| fm tone | 0 % to 100 % | The level of the FM tone: a sine that a second sine bends. |
| fm | 0 % to 100 % | How far the second sine bends the FM tone. At 0 the tone is a plain sine. |
| fm ratio | 0.5 x to 8.0 x | The pitch of the second sine, in times the note. 1 is bright, 2 is hollow, and a number that is not whole is like metal. |
| fm env | 0 % to 100 % | How much more the FM tone is bent at the start of a note. The envelope takes it away again: this is the knock of a donk. |
| sub | 0 % to 100 % | The level of the sub: a sine that goes round the filter and the drive, and so stays clean. |
| sub octave | 0, -1 | Where the sub is: at the note, or an octave under it. |
| bend from | -24 semitones to +48 semitones | Where a note starts, in semitones from its pitch. A little over 0 is the punch of a kick. Far over 0 with a long bend time is a bass drop. |
| bend time | 1.0 ms to 8.00 s | How long a note takes to come to its pitch from where it started. Hold it in beats for a drop that lands on the bar. |
| glide | 0.0 ms to 2.00 s | How long the pitch takes to slide from one note to the next, where the first still sounds. 0 is no slide. |
| filter | low pass, band pass, vowel | Low-pass takes the high end away. Band-pass keeps what is around the cutoff. Vowel is a mouth: a low cutoff is oo, then come oh, ah and eh, and a high cutoff is ee. |
| cutoff | 20 Hz to 20.00 kHz | Where the filter is with the wobble and the envelope at rest. The wobble opens it from here. |
| resonance | 0 % to 100 % | How much the filter rings at its cutoff. In the vowel filter: how clear the vowel is. |
| filter env | -5.00 octaves to +5.00 octaves | How far the envelope moves the cutoff at the start of a note, in octaves. Below 0 it moves it down. |
| filter decay | 1.0 ms to 5.00 s | How long the envelope of the filter and of the FM takes to fall. |
| filter sustain | 0 % to 100 % | Where that envelope settles while the key is held: 0 is at rest, 1 is where it started. |
| wobble | 0.0 octaves to 6.0 octaves | How far the wobble opens the filter, in octaves over the cutoff. At 0 there is no wobble. |
| wobble rate | 4 beats, 2 beats, 1 beat, 3/4 beat, 2/3 beat, 1/2 beat, 1/3 beat, 1/4 beat, 1/6 beat, 1/8 beat | How long one turn of the wobble takes, in beats of the song. It starts again with each note. Set it note by note from a pattern or an automation track. |
| wobble wave | sine, triangle, ramp up, ramp down, square | The wave of the wobble. Sine, triangle and ramp up start shut and open. Ramp down and square start open. |
| wobble fm | 0 % to 100 % | How far the wobble bends the FM tone as well. This is a growl. |
| drive | 0 % to 100 % | How hard the sound is pushed into the drive. |
| drive type | soft, hard, fold | Soft rounds the peaks off. Hard cuts them off flat. Fold turns them back on themselves. |
| drive place | after filter, before filter | After the filter, the drive is fed by what the filter lets through, and it screams where the filter rings. Before the filter, the filter smooths what the drive makes. |
| attack | 0.5 ms to 2.00 s | How long a note takes to reach full volume. A tenth of a second or more is a reverse bass. |
| decay | 1.0 ms to 10.00 s | How long it then takes to fall to the sustain level. |
| sustain | 0 % to 100 % | The level a held note settles at. |
| release | 1.0 ms to 5.00 s | How long a note takes to die away after its key is let go. |
| volume | -inf dB to +6.0 dB | How loud the module is. |
| punch | 0 % to 100 % | The hit at the start of a note: how much louder its first moment is than the rest of it. All the way up, the note starts four times as loud and is back at its level after a twentieth of a second. |

#### Sine

A plain sine wave, one note at a time: a new note takes over from the one before it. The simplest sound there is: for testing, and for sub bass.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| level | 0 % to 100 % | How loud each note is. |
| attack | 0.1 ms to 1.00 s | How long a note takes to reach its level. |
| release | 1.0 ms to 5.00 s | How long a note takes to die away after its key is let go. |

### Drums

#### Drum synth

Ten drums, worked out and not recorded. In any octave, C plays the kick, C sharp the rimshot, D the snare and D sharp the clap. F, G and A play the low, the middle and the high tom. F sharp plays the closed hat, G sharp the cowbell and A sharp the open hat. E and B play the drum below them.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| kick pitch | 30 Hz to 120 Hz | The note the kick settles on. |
| kick sweep | 0.0 octaves to 4.0 octaves | How far above its pitch the kick starts, in octaves. More gives more click. |
| kick decay | 20 ms to 2.00 s | How long the kick rings. |
| kick level | 0 % to 100 % | How loud the kick is. |
| snare pitch | 100 Hz to 400 Hz | The pitch of the body of the snare. |
| snare noise | 0 % to 100 % | How much of the snare is noise, and how little is body. |
| snare decay | 20 ms to 1.00 s | How long the snare rings. |
| snare level | 0 % to 100 % | How loud the snare is. |
| hat cutoff | 2.00 kHz to 12.00 kHz | Where the noise of the hat starts: higher is thinner and brighter. |
| hat decay | 5.0 ms to 400 ms | How long the closed hat rings. |
| open hat decay | 50 ms to 2.00 s | How long the open hat rings. |
| hat level | 0 % to 100 % | How loud the hats are. |
| volume | -inf dB to +6.0 dB | How loud the whole kit is. |
| clap decay | 50 ms to 1.00 s | How long the clap rings after its three quick claps. |
| clap level | 0 % to 100 % | How loud the clap is. |
| tom pitch | 60 Hz to 300 Hz | The pitch of the low tom. The middle tom is a fifth above it and the high tom an octave above it. |
| tom decay | 50 ms to 2.00 s | How long the toms ring. |
| tom level | 0 % to 100 % | How loud the toms are. |
| rimshot pitch | 200 Hz to 2.00 kHz | The pitch of the ring of the rimshot. |
| rimshot level | 0 % to 100 % | How loud the rimshot is. |
| cowbell pitch | 300 Hz to 1.20 kHz | The pitch of the cowbell. |
| cowbell decay | 20 ms to 1.00 s | How long the cowbell rings. |
| cowbell level | 0 % to 100 % | How loud the cowbell is. |
| kit | four drums, ten drums | Which notes play a drum. A kit of four drums is the kick, the snare and the two hats, and a note between them plays the drum below it: this is how a drum synth from an older project plays. |

#### Drum machine

Five kits of recorded drums. The notes are those of the drum synth: C plays the kick, C sharp the rimshot, D the snare and D sharp the clap. F, G and A play the low, the middle and the high tom. F sharp plays the closed hat, G sharp the cowbell and A sharp the open hat. E plays one more piece of percussion and B the cymbal. The notes below C-5 play the first set of the kit. The notes from C-5 up play its second set: more drums, where the kit has them. A note that the kit has no drum for is silent. A hit on a hat stops a hat that rings.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| kick pitch | -12 semitones to +12 semitones | How far the kick is from the pitch it was recorded at. Lower is also slower. |
| kick decay | 10 ms to 4.00 s | How long the kick rings. At the top, it rings as it was recorded. |
| kick level | 0 % to 100 % | How loud the kick is. |
| snare pitch | -12 semitones to +12 semitones | How far the snare is from the pitch it was recorded at. |
| snare decay | 10 ms to 4.00 s | How long the snare rings. At the top, it rings as it was recorded. |
| snare level | 0 % to 100 % | How loud the snare is. |
| hat pitch | -12 semitones to +12 semitones | How far the hats are from the pitch they were recorded at. |
| hat decay | 10 ms to 4.00 s | How long the closed hat rings. At the top, it rings as it was recorded. |
| open hat decay | 10 ms to 4.00 s | How long the open hat rings. At the top, it rings as it was recorded. |
| hat level | 0 % to 100 % | How loud the hats are. |
| clap pitch | -12 semitones to +12 semitones | How far the clap is from the pitch it was recorded at. |
| clap decay | 10 ms to 4.00 s | How long the clap rings. At the top, it rings as it was recorded. |
| clap level | 0 % to 100 % | How loud the clap is. |
| tom pitch | -12 semitones to +12 semitones | How far the toms are from the pitch they were recorded at. The congas and the bongos of a kit go with them. |
| tom decay | 10 ms to 4.00 s | How long the toms ring. At the top, they ring as they were recorded. |
| tom level | 0 % to 100 % | How loud the toms are. |
| rimshot pitch | -12 semitones to +12 semitones | How far the rimshot is from the pitch it was recorded at. |
| rimshot decay | 10 ms to 4.00 s | How long the rimshot rings. At the top, it rings as it was recorded. |
| rimshot level | 0 % to 100 % | How loud the rimshot is. |
| cowbell pitch | -12 semitones to +12 semitones | How far the cowbell is from the pitch it was recorded at. |
| cowbell decay | 10 ms to 4.00 s | How long the cowbell rings. At the top, it rings as it was recorded. |
| cowbell level | 0 % to 100 % | How loud the cowbell is. |
| percussion pitch | -12 semitones to +12 semitones | How far the piece on E is from the pitch it was recorded at. The piece is a clave, maracas, a tambourine or a hat closed with the foot: it goes by the kit. |
| percussion decay | 10 ms to 4.00 s | How long the piece on E rings. At the top, it rings as it was recorded. |
| percussion level | 0 % to 100 % | How loud the piece on E is. |
| cymbal pitch | -12 semitones to +12 semitones | How far the cymbal is from the pitch it was recorded at. |
| cymbal decay | 10 ms to 4.00 s | How long the cymbal rings. At the top, it rings as it was recorded. |
| cymbal level | 0 % to 100 % | How loud the cymbal is. |
| kit | analog 1980, analog 1981, rhythm box 1978, modern analog, acoustic | Which drums play. "analog 1980", "analog 1981" and "modern analog" are drum machines that work their sounds out. "rhythm box 1978" is an early drum machine with bongos and a conga. "acoustic" is a kit of real drums: a note played softly plays a drum that was hit softly. |
| volume | -inf dB to +6.0 dB | How loud the whole kit is. |

#### Metal drums

Twelve pieces of metal that are hit, worked out and not recorded. In any octave, C plays the barrel, C sharp the bar, D the lid, D sharp the chain and E the can. F, G and A play the low, the middle and the high pipe. F sharp plays the tick, G sharp the anvil, A sharp the plate and B the sheet. Each piece stands where the drum of the drum synth stands that does the same work: the barrel is the kick, the lid the snare, the pipes the toms, and the tick and the plate the two hats. A hit on the tick stops the plate. A key that is hit harder is louder and brighter.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| barrel pitch | 30 Hz to 200 Hz | The lowest tone of the barrel: an oil barrel that is hit on its top. |
| barrel ring | 50 ms to 4.00 s | How long the barrel rings. |
| barrel level | 0 % to 100 % | How loud the barrel is. |
| bar pitch | 300 Hz to 4.00 kHz | The lowest tone of the bar: a short bar of steel. |
| bar ring | 20 ms to 4.00 s | How long the bar rings. |
| bar level | 0 % to 100 % | How loud the bar is. |
| lid pitch | 100 Hz to 1.00 kHz | The lowest tone of the lid: the lid of a bin. |
| lid ring | 30 ms to 4.00 s | How long the lid rings. |
| lid level | 0 % to 100 % | How loud the lid is. |
| chain length | 30 ms to 2.00 s | How long the chain goes on falling. Its links fall fast at first, and then more and more slowly. |
| chain level | 0 % to 100 % | How loud the chain is. |
| can pitch | 150 Hz to 2.00 kHz | The lowest tone of the can. |
| can ring | 20 ms to 2.00 s | How long the can rings. |
| can level | 0 % to 100 % | How loud the can is. |
| pipe pitch | 60 Hz to 800 Hz | The lowest tone of the low pipe. The middle pipe is a fifth above it and the high pipe an octave. |
| pipe ring | 50 ms to 8.00 s | How long the pipes ring. |
| pipe level | 0 % to 100 % | How loud the pipes are. |
| plate pitch | 200 Hz to 3.00 kHz | The lowest tone of the plate. The tick is the same plate, held with a hand. |
| tick ring | 5.0 ms to 400 ms | How long the tick rings. |
| plate ring | 100 ms to 8.00 s | How long the plate rings. |
| plate level | 0 % to 100 % | How loud the tick and the plate are. |
| anvil pitch | 300 Hz to 4.00 kHz | The lowest tone of the anvil. |
| anvil ring | 50 ms to 8.00 s | How long the anvil rings. |
| anvil level | 0 % to 100 % | How loud the anvil is. |
| sheet pitch | 40 Hz to 600 Hz | The lowest tone of the sheet: a large sheet of steel. |
| sheet ring | 200 ms to 10.00 s | How long the sheet rings. Its shimmer comes up after the hit and stays as long. |
| sheet level | 0 % to 100 % | How loud the sheet is. |
| beater | 0 % to 100 % | What the kit is hit with: from a soft mallet, which gives the low tones of a piece, to a steel hammer, which gives all of them and a click. |
| dull | 0 % to 100 % | How much sooner the high tones of a piece die than its low ones. At 0 the metal is clean steel, and the high tones ring nearly as long. All the way up it is dull, as rusty metal is, or metal that lies on the ground. |
| bend | 0.0 semitones to 3.0 semitones | How far a hard hit lifts the pitch of a thin piece: the barrel, the lid, the can, the plate and the sheet. The pitch then falls back. The bar, the pipes and the anvil are stiff and do not bend. |
| rattle | 0 % to 100 % | The loose parts of the kit: they rattle while a piece moves far enough, and stop at once when it does not. The lid rattles most, then the can, the sheet, the barrel and the plate. |
| volume | -inf dB to +6.0 dB | How loud the whole kit is. |

#### FM drum

One drum made by FM: a wave whose pitch falls, and a second wave that bends the first. This gives hard kicks, zaps, snares, bells and hats that no filter makes. Each note is one hit, and the note says how high the drum is. A note that is played harder is louder. The drum rings for its decay, whatever the key does. Several of these, each on a track of its own, are a kit.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| pitch | -48 semitones to +48 semitones | How far the drum is from the note that plays it. At -24 it is two octaves under the note, so C-5 gives a low C of 65 Hz. |
| bend | -24 semitones to +72 semitones | How far over its pitch the drum starts. Under 0, it starts low and comes up. |
| bend time | 5.0 ms to 2.00 s | How long the drum takes to come to its pitch. Short is a knock, long is a zap. |
| decay | 10 ms to 4.00 s | How long the drum rings. |
| fm | 0 % to 100 % | How far the second wave bends the first at the start of a hit. More is a brighter, harder sound. |
| fm ratio | 0.2 x to 16.0 x | How many times as high as the drum the second wave is. At 1, 2 or 3 the overtones fit the drum. Between whole numbers they do not, which is the sound of metal. |
| fm decay | 5.0 ms to 4.00 s | How long the bend by the second wave lasts. Short, only the start of the hit is bright. Long, the whole hit is. |
| fm feedback | 0 % to 100 % | How far the second wave bends itself. All the way up it is a noise with a pitch. |
| noise level | 0 % to 100 % | How loud the noise is: the wires of a snare, the hiss of a hat. |
| noise decay | 10 ms to 4.00 s | How long the noise lasts. |
| volume | -inf dB to +6.0 dB | How loud the drum is. |

#### Electronic drum

One electronic drum with the three parts that the first electronic kits had: a tone that bends, a noise through a filter, and a click. Each note is one hit, and the note says how high the drum is, so one module is a row of toms. A note that is played harder is louder. The drum rings for its decay, whatever the key does. Several of these, each on a track of its own, are a kit.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| pitch | -48 semitones to +48 semitones | How far the tone is from the note that plays the drum. At -12 it is one octave under the note. |
| bend | -24 semitones to +48 semitones | How far over its pitch the drum starts. The tone and the filter of the noise start there and come down together. Under 0, they start low and come up. |
| bend time | 5.0 ms to 2.00 s | How long the drum takes to come to its pitch. |
| tone level | 0 % to 100 % | How loud the tone is. |
| tone decay | 10 ms to 4.00 s | How long the tone rings. |
| noise level | 0 % to 100 % | How loud the noise is. A snare is mostly noise. |
| noise decay | 10 ms to 4.00 s | How long the noise lasts. |
| noise cutoff | 200 Hz to 16.00 kHz | Where the filter of the noise ends up. Lower is a duller noise. |
| click level | 0 % to 100 % | How loud the click at the very start is: the stick on the drum. |
| volume | -inf dB to +6.0 dB | How loud the drum is. |

#### Kick

A kick drum whose tail is a note: the kick of the hard dance styles, which is played as a bass line. Each note is one kick. It starts high and comes down fast to the pitch of its note, and that low tone is its tail. A note that is played harder is louder. For a kick as a drum has it, keep "sustain" at nothing: the tail dies by itself. For a bass line, turn "sustain" up: the tail then lasts as long as the note.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| pitch | -48 semitones to +24 semitones | How far the tail is from the note that plays the kick. At -24 it is two octaves under the note, so C-5 gives a low C of 65 Hz. |
| bend | 0.0 semitones to 72.0 semitones | How far over its tail the kick starts. More is a harder knock. |
| bend time | 5.0 ms to 1.00 s | How long the kick takes to come down to its tail. Short is a click, long is a zap. |
| decay | 20 ms to 5.00 s | How long the kick takes to die by itself. With "sustain" up, it is how long the tail takes to fall to that level. |
| sustain | 0 % to 100 % | How loud the tail stays while the note is held. At nothing the kick dies by itself, whatever the key does. Higher, the tail is a bass note that lasts until the note is let go. |
| release | 5.0 ms to 1.00 s | How long the part of the tail that "sustain" holds takes to die once the note is let go. |
| click level | 0 % to 100 % | How loud the click at the very start is. The drive and the filter do not change it. |
| drive | 0 % to 100 % | How hard the kick is pushed into a soft ceiling. This makes its wave square and its tail as loud as its start, with a buzz on top. |
| cutoff | 100 Hz to 20.00 kHz | Where the filter after the drive is. It takes the buzz above this away. |
| volume | -inf dB to +6.0 dB | How loud the kick is. |

### Sample-Based

#### Sample player

Plays samples. As a kit, each note from C-4 up plays one slot at its own pitch, to its end. As keys, one slot is played at the pitch of the note.

Inputs: none. Outputs: out. 16 sample slots.

| Setting | Values | What it does |
|---|---|---|
| mode | kit, keys | Kit: every slot has a note of its own. Keys: one slot is played up and down the keyboard. |
| slot | 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16 | The slot that is played, when the mode is keys. |
| root note | C--1 to G-9 | The note at which the sample plays at its own pitch, when the mode is keys. |
| attack | 0.1 ms to 2.00 s | How long a note takes to fade in. |
| release | 1.0 ms to 5.00 s | How long a note takes to fade out after its key is let go. A kit plays each sample to its end. |
| loop | off, on | On: the sample, or the part between its loop points, goes round for as long as the key is held. A loop that is set to go back and forth in the sample editor does so. |
| volume | -inf dB to +6.0 dB | How loud the module is. |

#### Beat slicer

Plays the slices of a drum loop as notes. Load a loop, open it in the sample editor and put in slice markers, by hand or found from the drum hits: each note from the first note up plays one slice. "Sync to tempo" keeps the slices to the tempo of the song, and "quantize" moves them to a grid. A sample with no slice markers is played as a sample player plays it: the first note plays it as it was recorded, and other notes play it higher or lower. In the sample editor, "Extract" puts each slice that is picked into a slot of its own. In the pattern editor the effect S0x plays the note x times in its row, and E0x plays the slice x times over. R00 plays it backwards, and Oxx starts it xx 256ths of the way in.

Inputs: none. Outputs: out. 16 sample slots.

| Setting | Values | What it does |
|---|---|---|
| first note | C--1 to G-9 | The note that plays the first slice. The next note up plays the second, and so on. It is also the note that plays a sample with no slice markers as it was recorded. |
| pitch | -24 semitones to +24 semitones | Plays every slice higher or lower, and so faster or slower. With "preserve pitch" on, a slice that is fitted to the tempo or to the grid lasts as long at any pitch. |
| play | one shot, while held | One shot: a slice plays to its end whatever the key does. While held: it stops when the key is let go. |
| cut | off, on | On: a new slice cuts off the one that is sounding, as in the loop itself. Off: slices ring over each other. |
| volume | -inf dB to +6.0 dB | How loud the module is. |
| play on | off, on | On: a slice does not stop at the next marker. It plays on through the loop until another note starts, or to the end of the sample, so there is no silence between the notes. With "cut" off, or with "play" at "while held", it is the end of the sample or the key that stops it. |
| slot | 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16 | The slot whose sample the notes play. |
| sync to tempo | off, on | On: the slices keep to the tempo of the song, also while the tempo changes: a slice lasts as many beats of the song as it has beats of the loop. It does nothing to a sample with no slice markers. |
| beats | 0.0 beats to 256 beats | How many beats the sample lasts: this says what its own tempo is. At 0 it is worked out from how long the sample is: 1, 2, 4, 8 beats and so on, whichever makes its tempo nearest to 120. |
| preserve pitch | off, on | What fits a slice to the tempo or to the grid. Off: it is played faster or slower, and so higher or lower, as a tape is. On: it is stretched, and keeps its pitch. Each hit is played once as it is, and what comes after it in the slice is made longer. A slice that must be shorter is cut off. |
| quantize | off, on | On: every slice lasts a whole number of places of the grid, the nearest to what it has, so that every marker falls on the grid of the tempo of the sample. It does nothing to a sample with no slice markers. |
| quantize grid | 1/4, 1/8, 1/16, 1/32 | The grid that slices are moved to, as a length of a note: 1/16 is four places in a beat. |
| speed | normal, half (tape), double (tape), half (stretch), double (stretch) | Plays every slice at half or at double its speed, on top of what the other settings do. Half (tape) and double (tape): as a tape does, so at half the speed a slice lasts twice as long and is an octave lower, and at double the speed it lasts half as long and is an octave higher. Half (stretch) and double (stretch): the pitch stays. At half the speed each hit is played once and what comes after it is made longer. At double the speed a slice of a loop is cut off where the next begins, and a sample with no slice markers is made shorter as a whole. A stretch starts with the next note. |

| Effect | Name | What it does, and what its number means |
|---|---|---|
| `E` | Repeat | Plays the slice this many times over, then stops |
| `R` | Reverse | Plays the slice backwards. The number is not used |
| `O` | Offset | Starts the slice part of the way in: 80 is half way |

#### Clip player

Plays recorded loops and clips in time with the song, at its own pitch whatever the tempo is. Each note from the first note up plays the clip of one slot. Each clip lasts a set number of beats. The number is worked out from the length of the clip, and can be changed beside its slot. Where a clip has loop points, set in the sample editor, the part between them is the clip. In the pattern editor the effect Oxx starts a clip xx 256ths of the way in.

Inputs: none. Outputs: out. 8 sample slots.

| Setting | Values | What it does |
|---|---|---|
| first note | C--1 to G-9 | The note that plays the first slot. The next note up plays the second, and so on. |
| fit | stretch, tape, off | Stretch: the clip keeps to the tempo of the song and keeps its pitch. Tape: it keeps to the tempo by being played faster or slower, and so higher or lower. Off: it plays as it was recorded, whatever the tempo is. |
| play | round, once | Round: the clip goes round and round until the note ends. Once: it plays to its end whatever the key does. |
| start | from its start, with the song | From its start: a note starts the clip from the beginning. With the song: the clip keeps its place in the song, as a loop that goes round from the start of the song. So a note that is played late is still in time. |
| cut | off, on | On: a new clip ends the one that is sounding. Off: they sound together. |
| pitch | -24 semitones to +24 semitones | Moves the clips up or down in pitch. They last as long. It does nothing to a clip that is fitted like a tape. |
| volume | -inf dB to +6.0 dB | How loud the module is. |
| beats 1 | 0.0 beats to 256 beats | How many beats the clip in this slot lasts. At 0 it is worked out from how long the clip is: 1, 2, 4, 8 beats and so on, whichever makes its own tempo nearest to 120. |
| beats 2 | 0.0 beats to 256 beats | How many beats the clip in this slot lasts. At 0 it is worked out from how long the clip is: 1, 2, 4, 8 beats and so on, whichever makes its own tempo nearest to 120. |
| beats 3 | 0.0 beats to 256 beats | How many beats the clip in this slot lasts. At 0 it is worked out from how long the clip is: 1, 2, 4, 8 beats and so on, whichever makes its own tempo nearest to 120. |
| beats 4 | 0.0 beats to 256 beats | How many beats the clip in this slot lasts. At 0 it is worked out from how long the clip is: 1, 2, 4, 8 beats and so on, whichever makes its own tempo nearest to 120. |
| beats 5 | 0.0 beats to 256 beats | How many beats the clip in this slot lasts. At 0 it is worked out from how long the clip is: 1, 2, 4, 8 beats and so on, whichever makes its own tempo nearest to 120. |
| beats 6 | 0.0 beats to 256 beats | How many beats the clip in this slot lasts. At 0 it is worked out from how long the clip is: 1, 2, 4, 8 beats and so on, whichever makes its own tempo nearest to 120. |
| beats 7 | 0.0 beats to 256 beats | How many beats the clip in this slot lasts. At 0 it is worked out from how long the clip is: 1, 2, 4, 8 beats and so on, whichever makes its own tempo nearest to 120. |
| beats 8 | 0.0 beats to 256 beats | How many beats the clip in this slot lasts. At 0 it is worked out from how long the clip is: 1, 2, 4, 8 beats and so on, whichever makes its own tempo nearest to 120. |

| Effect | Name | What it does, and what its number means |
|---|---|---|
| `O` | Offset | Starts the clip part of the way in: 80 is half way |

#### SF2 player

Plays an instrument of a SoundFont file (.sf2). The instruments of the file are listed by name in the panel of the module, and one is chosen. Each note plays the recorded sounds the file has for that note and velocity, with the envelopes, the filter and the vibrato that the file sets.

Inputs: none. Outputs: out. One sample slot.

| Setting | Values | What it does |
|---|---|---|
| volume | -inf dB to +6.0 dB | How loud the module is. |
| pitch | -24 semitones to +24 semitones | How many semitones every note is moved up or down. |
| fine | -100 cents to +100 cents | How far every note is moved up or down in cents: hundredths of a semitone. |

#### Long file player

Plays a long recording straight from the disk, so that it does not have to fit in memory. Load a wav file into its slot. Then, in the Song tab, a double click on its lane puts the file there as a block. The block can be moved, made shorter from either end and copied, and the file is heard from the right place wherever the song is started. It is heard only while the song plays: not while a pattern plays by itself, and not from the note keys.

Inputs: none. Outputs: out. One sample slot.

| Setting | Values | What it does |
|---|---|---|
| volume | -inf dB to +6.0 dB | How loud the file is. |
| pan | -100 % to 100 % | Where the file is between left and right: one of its two sides is turned down. |

#### Granular synth

Each note is a cloud of many tiny pieces of the sample in its slot, taken from around one place in it. With travel at 0 the place stays still, and a moment of the sample is held for as long as the key is. Move the position with a modulator or a pattern to play the sample by hand. Where the sample has loop points, set in the sample editor, only the part between them is used.

Inputs: none. Outputs: out. One sample slot.

| Setting | Values | What it does |
|---|---|---|
| position | 0 % to 100 % | Where in the sample the pieces are taken from: 0 is its start and 1 its end. |
| travel | -200 % to 200 % | How fast the place moves through the sample while a note is held: 0 stays, 1 goes as fast as it was recorded, and below 0 goes back. At the end it goes round to the start. The pitch stays that of the note. |
| size | 5.0 ms to 500 ms | How long each piece is. Short ones buzz, and long ones keep more of the sample as it was. |
| density | 1.0 pieces to 16.0 pieces | How many pieces of a note sound at once. With 1 there is a gap between them. |
| scatter | 0.0 ms to 1.00 s | How far from the place each piece can be taken, at random. At 0 they all come from the same place. |
| detune | 0.0 cents to 1200.0 cents | How far out of tune each piece can be, at random. |
| spread | 0 % to 100 % | How far to the left or the right each piece can be, at random. |
| backwards | 0 % to 100 % | How many of the pieces are played backwards: 0 is none and 1 is all. |
| root note | C--1 to G-9 | The note that plays the sample at the pitch it was recorded at. |
| pitch | -24 semitones to +24 semitones | Moves every note up or down in pitch. |
| attack | 0.5 ms to 5.00 s | How long a note takes to reach full volume. |
| decay | 1.0 ms to 5.00 s | How long it then takes to fall to the sustain level. |
| sustain | 0 % to 100 % | The level a held note settles at. |
| release | 1.0 ms to 10.00 s | How long a note takes to die away after its key is let go. |
| volume | -inf dB to +6.0 dB | How loud the module is. |

### Other Input

#### Sound card in

Puts out what comes in from the sound card: a microphone, a guitar or a drum machine. The input is chosen on the Settings tab, and is off until you choose one. To hear it, link it to an effect or to the sound card out. Use headphones with a microphone: a loudspeaker feeds back into it. To record without hearing it, mute the module: it is recorded all the same.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| gain | -inf dB to +36.0 dB | How much louder or quieter the sound is made as it comes in. |
| sides | both, left, right, mixed | Which side of the sound card is used. Left or right is for one microphone or guitar, plugged into one side: it is put in the middle. Mixed puts both sides in the middle. |

#### Looper

Records what comes in into eight loops, while the song plays or on their own, and plays them in time. Each slot has an output of its own. The button of a slot is one note, from C-4 up: press it to record, to play, and to add a layer. Press it twice to stop, and hold it to clear the slot. Other octaves do one thing each: C-5 records, C-6 plays, C-7 adds a layer, C-3 stops, C-2 undoes and C-1 clears.

Inputs: in. Outputs: slot 1, slot 2, slot 3, slot 4, slot 5, slot 6, slot 7, slot 8. 8 sample slots.

| Setting | Values | What it does |
|---|---|---|
| volume 1 | -inf dB to +6.0 dB | How loud the loop in slot 1 is. |
| volume 2 | -inf dB to +6.0 dB | How loud the loop in slot 2 is. |
| volume 3 | -inf dB to +6.0 dB | How loud the loop in slot 3 is. |
| volume 4 | -inf dB to +6.0 dB | How loud the loop in slot 4 is. |
| volume 5 | -inf dB to +6.0 dB | How loud the loop in slot 5 is. |
| volume 6 | -inf dB to +6.0 dB | How loud the loop in slot 6 is. |
| volume 7 | -inf dB to +6.0 dB | How loud the loop in slot 7 is. |
| volume 8 | -inf dB to +6.0 dB | How loud the loop in slot 8 is. |
| speed 1 | half, normal, double | Slot 1 plays at half its speed and an octave lower, or at double its speed and an octave higher. |
| speed 2 | half, normal, double | Slot 2 plays at half its speed and an octave lower, or at double its speed and an octave higher. |
| speed 3 | half, normal, double | Slot 3 plays at half its speed and an octave lower, or at double its speed and an octave higher. |
| speed 4 | half, normal, double | Slot 4 plays at half its speed and an octave lower, or at double its speed and an octave higher. |
| speed 5 | half, normal, double | Slot 5 plays at half its speed and an octave lower, or at double its speed and an octave higher. |
| speed 6 | half, normal, double | Slot 6 plays at half its speed and an octave lower, or at double its speed and an octave higher. |
| speed 7 | half, normal, double | Slot 7 plays at half its speed and an octave lower, or at double its speed and an octave higher. |
| speed 8 | half, normal, double | Slot 8 plays at half its speed and an octave lower, or at double its speed and an octave higher. |
| backwards 1 | off, on | On: the loop in slot 1 plays from its end to its start. |
| backwards 2 | off, on | On: the loop in slot 2 plays from its end to its start. |
| backwards 3 | off, on | On: the loop in slot 3 plays from its end to its start. |
| backwards 4 | off, on | On: the loop in slot 4 plays from its end to its start. |
| backwards 5 | off, on | On: the loop in slot 5 plays from its end to its start. |
| backwards 6 | off, on | On: the loop in slot 6 plays from its end to its start. |
| backwards 7 | off, on | On: the loop in slot 7 plays from its end to its start. |
| backwards 8 | off, on | On: the loop in slot 8 plays from its end to its start. |
| beats 1 | 0.0 beats to 256 beats | How many beats the loop in slot 1 lasts. It is set when a loop is recorded. At 0, a sample that is put in the slot lasts the nearest whole number of beats. |
| beats 2 | 0.0 beats to 256 beats | How many beats the loop in slot 2 lasts. It is set when a loop is recorded. At 0, a sample that is put in the slot lasts the nearest whole number of beats. |
| beats 3 | 0.0 beats to 256 beats | How many beats the loop in slot 3 lasts. It is set when a loop is recorded. At 0, a sample that is put in the slot lasts the nearest whole number of beats. |
| beats 4 | 0.0 beats to 256 beats | How many beats the loop in slot 4 lasts. It is set when a loop is recorded. At 0, a sample that is put in the slot lasts the nearest whole number of beats. |
| beats 5 | 0.0 beats to 256 beats | How many beats the loop in slot 5 lasts. It is set when a loop is recorded. At 0, a sample that is put in the slot lasts the nearest whole number of beats. |
| beats 6 | 0.0 beats to 256 beats | How many beats the loop in slot 6 lasts. It is set when a loop is recorded. At 0, a sample that is put in the slot lasts the nearest whole number of beats. |
| beats 7 | 0.0 beats to 256 beats | How many beats the loop in slot 7 lasts. It is set when a loop is recorded. At 0, a sample that is put in the slot lasts the nearest whole number of beats. |
| beats 8 | 0.0 beats to 256 beats | How many beats the loop in slot 8 lasts. It is set when a loop is recorded. At 0, a sample that is put in the slot lasts the nearest whole number of beats. |
| length | as played, 1 bar, 2 bars, 4 bars, 8 bars | As played: a recording goes on until you press again. Or it ends by itself after this many bars. |
| starts on | bar, beat, at once | What you press is done on the next bar, on the next beat, or at once. A press that is a little late still counts for the bar or beat before. |
| button | play first, overdub first | What the button of a slot does after a recording: play the loop, or add a layer to it. |
| sets tempo | off, on | On: the first loop that is recorded while the song is stopped sets the tempo of the song. |

#### MIDI out

Plays a hardware synth: the notes it is played are sent to the MIDI outputs chosen in the settings. It makes no sound of its own.

Inputs: none. Outputs: none.

| Setting | Values | What it does |
|---|---|---|
| channel | 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16 | The MIDI channel the notes are sent on. |

### Voice Manipulation

#### VocalNoot

Sings the words in its slots. The voice is worked out as it plays: a buzz at the pitch of the note, shaped by a model of the mouth. So the mouth can be moved while a note is held. A slot holds a line of words. Marks in square brackets give the letters before them a pitch and a length in steps: He[C4:3]llo[E4:1]. What is in round brackets at the end is sung when the key is let go: Ooh(Aah). Sounds can be written between slashes: /m ee - k oo/. A comma is a pause of one step in which the singer takes a breath, and a full stop is a silent one: ,[:3] makes it three steps long. A slot with no words sings "ah". A slot can also be sung one syllable for each note of its track, at the pitch of the note: then the pattern has the tune, and a comma is a syllable of its own, so that a note takes the breath.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| slots | pitched, fixed | Pitched: a track of a pattern sings one slot, and the note says how far above or below the root note all of it is sung. Fixed: each slot has a key of its own, and is sung at the pitches written in it. |
| root note | C--1 to G-9 | Pitched, a note here sings a slot as it is written. A slot with no pitches is sung at the note played. |
| first key | C--1 to G-9 | Fixed, the key that sings slot 1. The other slots follow it, one key each. |
| step | 20 ms to 2.00 s | How long one step of the lengths in the slots lasts. In beats, it follows the tempo. |
| size | 0 % to 100 % | The length of the throat. Small is a child, the middle a woman, large a man, larger still a giant. |
| effort | 0 % to 100 % | How hard the voice is pushed. Low is soft, the middle is plain, high is pressed, bright and buzzy. |
| breath | 0 % to 100 % | Air mixed into the buzz. With effort right down and breath right up it is a whisper. |
| growl | 0 % to 100 % | A second, rough voice an octave below the note, as in the deep style of throat singing. |
| vibrato | 0 % to 100 % | How far the pitch of a held note wobbles. It comes in a moment after the note starts. |
| vibrato rate | 3 Hz to 9 Hz | How fast the pitch wobbles. |
| drift | 0 % to 100 % | Small, slow, uneven changes of pitch and loudness. At nothing a held note is dead straight. |
| glide | 1.0 ms to 1.00 s | How long the pitch takes to go from one note to the next in a line, and to a note that slides. |
| open | 0 % to 100 % | The jaw. Towards shut, every vowel moves to "ee" and "oo". Towards open, to "ah". |
| front | 0 % to 100 % | The tongue. Towards the back, every vowel moves to "oo". Towards the front, to "ee". |
| round | 0 % to 100 % | The lips, from spread to rounded. Rounding makes the vowel darker. |
| nasal | 0 % to 100 % | How much of the sound goes through the nose. All the way, it is a hum. |
| overtone | 0 % to 100 % | How strongly the mouth picks out one overtone of the note as a whistle, as in throat singing. |
| harmonic | 4 to 16 | Which overtone is picked out. Moving this plays a tune of whistles over a note that stays. |
| morph | 5.0 ms to 2.00 s | How long the mouth takes to move from one vowel to the next. |
| release | 10 ms to 5.00 s | How long the sound takes to die away when the key is let go. |
| consonants | 0 % to 100 % | How strong the consonants are. At nothing only the vowels are left. |
| voices | 1 to 8 | How many notes can sing at once. |
| volume | -inf dB to +6.0 dB | How loud it is. |
| after the last | start again, stop | For a slot that is sung one syllable for each note. After its last syllable a track starts the line again, or it stops: it then sings nothing more until its pattern is at its top again. |
| breaths | 0 % to 100 % | How loud the breaths are that the singer takes: at a comma in a line, and where a pattern has the effect B. At nothing there are none. |
| hiss | 0 % to 100 % | How loud the sounds that hiss are: s, z, sh, ch, j, f, v and th. Turn it down if they are too sharp. |

| Effect | Name | What it does, and what its number means |
|---|---|---|
| `G` | Slide | Glides to this note. The sound that is held carries on, and the slot does not start again |
| `Y` | Syllable | Where each note sings one syllable of the slot: this note sings the syllable with this number, and the notes after it carry on from there. 01 is the first |
| `W` | Words | From here on the track sings the slot with this number, from its first word: 03 is slot 3, and 0A is slot 10. It holds to the end of the pattern or the next W, and needs no note in its row. 00 is the track's own slot |
| `B` | Breath | The singer takes a breath here, in a row with no note. What the track was singing ends as it does at a new note, and no syllable is used up. It is as loud as the breaths are set |

#### AutoNoot

Plays a recording of one voice, or of one instrument that plays one note at a time, with its notes put on new pitches. Load a recording and its notes are found. Then they can be moved to the nearest notes of the key (the knob correct), or one by one by hand (Edit notes, in the full view). Or a pattern can say what is sung: the recording plays along with the pattern, the words and their timing stay, and each note is the pitch from there on. Each track is a voice of its own, so a second track sings the same recording at another pitch, and so on: that gives a chord. The + Track button of the pattern editor adds one. The effect P goes on from a place that was marked in the recording, and O from a bar of it. So a phrase can be sung again, or left out. The mouth keeps its size, so a voice that is moved still sounds like the same person. Breath and sounds like s and t are never moved. Chords in a recording cannot be taken apart.

Inputs: none. Outputs: out. One sample slot.

| Setting | Values | What it does |
|---|---|---|
| tuned by | its notes, a pattern | Its notes: the recording plays as it was sung, each note as far put right as Correct says, and the notes of the first track do nothing. A pattern: the notes of the first track, or the note keys, say which pitch it has. In both, each track after the first sings along at the pitch of its own notes. |
| starts | with the pattern, on a note | With the pattern: row 00 is the start of the recording, and playing from any row plays the right place in it. On a note: the first note after a note off starts it from the top. While no pattern plays it, a note key starts it as well. |
| no note | nearest in key, as sung, silent | What is heard where the first track holds no note. Nearest: the nearest note of the key of the song, or the nearest of all twelve if no key is set. Or as it was sung, or nothing. The other tracks are heard only while they hold a note. |
| correct | 0 % to 100 % | How far each note is moved to the nearest note of the key of the song, or of all twelve if no key is set. At 0 it is as it was sung. It is for a recording that is tuned by its notes. |
| speed | 0.0 ms to 500 ms | How long the voice takes to get to a new note of the pattern. At 0 it is there at once, which is the hard, stepped sound. 80 ms or more sounds sung. |
| vibrato | 0 % to 100 % | How much of the vibrato is kept. |
| drift | 0 % to 100 % | How much is kept of the slow drift of the voice away from the middle of its note. |
| slides | 0 % to 100 % | How much is kept of the slides between notes. A pattern that tunes it has slides of its own, by Speed, and leaves these out. |
| size | 0 % to 100 % | The size of the throat. The middle is as it was sung, lower is smaller. It does not change the pitch. |
| move all | -24 semitones to +24 semitones | Moves everything that is sung up or down. |
| breath | 0 % to 100 % | How loud the parts with no pitch are: breath, s, t and k. |
| volume | -inf dB to +6.0 dB | How loud the module is. |
| sung at | 30.0 bpm to 300.0 bpm | The tempo that the recording was sung at. It is set to the tempo of the song when a recording is loaded. |
| follow tempo | off, on | On: the recording is made faster or slower to keep to the tempo of the song, from the tempo it was sung at. Off: it plays at its own speed. |
| from bar | 1 to 999 | The bar of the recording that it starts from. |
| split notes | 0 % to 100 % | How readily a long sound is split into notes. Turn it up if two notes were taken for one. |

| Effect | Name | What it does, and what its number means |
|---|---|---|
| `G` | Slide | Slides to the note over xx 64ths of a beat: 40 is one beat |
| `O` | Offset | Goes on from bar xx of the recording: 01 is the first. It needs no note |
| `P` | Place | Goes on from place xx, as marked on the page with the notes: 01 is the start. It needs no note |
| `L` | Let go | From here on it is as it was sung, whatever the note is |

#### UtaNoot

Sings the words in its slots with a recorded voice, from a voice bank made for the UTAU program. Choose the folder or the zip file of a bank. The project names the bank and holds nothing of it, so the bank has to stay where it is. The kind of bank is worked out from the names of its pieces. For a bank of Japanese syllables, type kana or Latin letters: ka ze ga. For a bank of English sounds, type English words. The language of the words can also be chosen: a bank of Japanese syllables then sings English words with the syllables that are nearest to them, so that "street light" is sung as "su to ri to, ra i to". For any other bank, type the names of its pieces. The name of a piece can always be written between slashes: /- ka/. The rest is as on VocalNoot. Marks in square brackets give the letters before them a pitch and a length in steps: ka[C4:3]ze[E4:1]. What is in round brackets at the end is sung when the key is let go. A comma is a pause of one step in which the singer takes a breath, and a full stop is a silent one. A slot can also be sung one syllable for each note of its track, at the pitch of the note: then the pattern has the tune.

Inputs: none. Outputs: out. One sample slot.

| Setting | Values | What it does |
|---|---|---|
| slots | pitched, fixed | Pitched: a track of a pattern sings one slot, and the note says how far above or below the root note all of it is sung. Fixed: each slot has a key of its own, and is sung at the pitches written in it. |
| root note | C--1 to G-9 | Pitched, a note here sings a slot as it is written. A slot with no pitches is sung at the note played. |
| first key | C--1 to G-9 | Fixed, the key that sings slot 1. The other slots follow it, one key each. |
| step | 20 ms to 2.00 s | How long one step of the lengths in the slots lasts. In beats, it follows the tempo. |
| size | 0 % to 100 % | The size of the throat. The middle is as it was recorded, lower is smaller. It does not change the pitch. |
| vibrato | 0 % to 100 % | How far the pitch of a held note wobbles. It comes in a moment after the note starts. |
| vibrato rate | 3 Hz to 9 Hz | How fast the pitch wobbles. |
| drift | 0 % to 100 % | Small, slow, uneven changes of pitch and loudness. At nothing a held note is dead straight. |
| glide | 1.0 ms to 1.00 s | How long the pitch takes to go from one note to the next in a line, and to a note that slides. |
| release | 10 ms to 5.00 s | How long the sound takes to die away when the key is let go. |
| consonants | 0 % to 100 % | How loud the parts with no pitch are: s, t, k and the like. As recorded at 0.8. |
| voices | 1 to 8 | How many notes can sing at once. |
| volume | -inf dB to +6.0 dB | How loud it is. |
| after the last | start again, stop | For a slot that is sung one syllable for each note. After its last syllable a track starts the line again, or it stops: it then sings nothing more until its pattern is at its top again. |
| breaths | 0 % to 100 % | How loud the breaths are that the singer takes: at a comma in a line, and where a pattern has the effect B. A breath that the bank has is used, and one is made for a bank with none. At nothing there are none. |
| voice | first, second, third, fourth | Which voice of the bank sings, where a bank has more than one: a soft one beside its usual one. |
| language | of the bank, English, Japanese | What the Latin letters in the slots are read as. Of the bank: as the bank is. English: English words. A bank of Japanese syllables sings them with the syllables that are nearest to them. Japanese: syllables, as ka ze ga. A bank of English sounds sings them with the sounds that are nearest to them. Kana is always Japanese. |

| Effect | Name | What it does, and what its number means |
|---|---|---|
| `G` | Slide | Glides to this note. The sound that is held carries on, and the slot does not start again |
| `Y` | Syllable | Where each note sings one syllable of the slot: this note sings the syllable with this number, and the notes after it carry on from there. 01 is the first |
| `W` | Words | From here on the track sings the slot with this number, from its first word: 03 is slot 3, and 0A is slot 10. It holds to the end of the pattern or the next W, and needs no note in its row. 00 is the track's own slot |
| `B` | Breath | The singer takes a breath here, in a row with no note. What the track was singing ends as it does at a new note, and no syllable is used up. It is as loud as the breaths are set |

### Dynamics

#### Compressor

Turns the loud parts down, so that the level is more even. To have one sound duck under another, such as a bass under a kick drum, link the other sound to the key input (the small port on the left, marked KEY). Then set the compressor to listen to the key.

Inputs: in, key. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| threshold | -inf dB to +0.0 dB | The level above which the sound is turned down. |
| ratio | 1.0 to 1 to 20.0 to 1 | How much it is turned down: at 4 to 1, 4 dB over the threshold comes out as 1 dB over. |
| attack | 0.1 ms to 200 ms | How quickly it turns the sound down when it gets loud. |
| release | 5.0 ms to 2.00 s | How quickly it lets go when the sound gets quiet again. |
| knee | +0.0 dB to +24.0 dB | How gradually it starts to work around the threshold. 0 is all at once. |
| gain | +0.0 dB to +24.0 dB | Makes the whole sound louder afterwards, to make up for what was turned down. |
| listen to | in, key | In: it is the sound itself that turns it down. Key: it is the sound at the key input. |

#### Multi-band compressor

Cuts the sound into low, middle and high, and turns the loud parts of each down by itself. So a loud kick drum does not pull the cymbals down with it. It is mostly used on a whole mix, or on a whole kit. With the ratio of a band at 1 that band is left alone, and its gain makes it louder or quieter.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| low split | 40 Hz to 1.00 kHz | Where the low band ends and the middle one starts. |
| high split | 1.00 kHz to 16.00 kHz | Where the middle band ends and the high one starts. |
| attack | 0.1 ms to 200 ms | How quickly every band is turned down when it gets loud. |
| knee | +0.0 dB to +24.0 dB | How gradually every band starts to be turned down around its threshold. 0 is all at once. |
| low threshold | -inf dB to +0.0 dB | The level above which the low band is turned down. |
| low ratio | 1.0 to 1 to 20.0 to 1 | How much the low band is turned down: at 4 to 1, 4 dB over the threshold comes out as 1 dB over. |
| low release | 5.0 ms to 2.00 s | How quickly the low band is let go when it gets quiet again. |
| low gain | -24.0 dB to +24.0 dB | Makes the low band louder or quieter afterwards. |
| mid threshold | -inf dB to +0.0 dB | The level above which the middle band is turned down. |
| mid ratio | 1.0 to 1 to 20.0 to 1 | How much the middle band is turned down. |
| mid release | 5.0 ms to 2.00 s | How quickly the middle band is let go when it gets quiet again. |
| mid gain | -24.0 dB to +24.0 dB | Makes the middle band louder or quieter afterwards. |
| high threshold | -inf dB to +0.0 dB | The level above which the high band is turned down. |
| high ratio | 1.0 to 1 to 20.0 to 1 | How much the high band is turned down. |
| high release | 5.0 ms to 2.00 s | How quickly the high band is let go when it gets quiet again. |
| high gain | -24.0 dB to +24.0 dB | Makes the high band louder or quieter afterwards. |

#### Limiter

Keeps the sound under a ceiling, whatever comes in. It looks ahead to do that cleanly, so what comes out is a little late, and the program lines the other paths up with it.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| ceiling | -24.0 dB to +0.0 dB | The level nothing gets above. |
| release | 10 ms to 1.00 s | How quickly it lets go after a peak. |

#### Gate

Lets the sound through while it is loud enough and turns it down while it is not: to cut the noise between notes, or to chop one sound in time with another. For that, link the other sound to the key input (the small port on the left, marked KEY) and set it to listen to the key.

Inputs: in, key. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| threshold | -inf dB to +0.0 dB | How loud the sound that is listened to has to be for the gate to open. |
| attack | 0.1 ms to 100 ms | How quickly the gate opens. |
| hold | 1.0 ms to 2.00 s | How long the gate stays open after the sound drops below the threshold. |
| release | 1.0 ms to 5.00 s | How quickly the gate shuts after that. |
| range | -inf dB to +0.0 dB | How far the sound is turned down while the gate is shut. At the bottom, nothing gets through. |
| listen to | in, key | In: the gate listens to the sound it lets through. Key: it listens to its key input. |

### EQ and filter

#### Filter

Takes part of the sound away: the high end, the low end, or all but a band.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| type | low pass, band pass, high pass | Low pass keeps what is below the cutoff, high pass what is above it, and band pass what is around it. |
| cutoff | 20 Hz to 20.00 kHz | Where the filter works. |
| resonance | 0 % to 100 % | How much the filter rings at its cutoff. |

#### Equaliser

Twelve bands that make parts of the sound louder or quieter. The panel has a slider for each, from low to high, and the bands are numbered from the left. The first is the lows and the twelfth is the highs. The ten between them, band 2 to band 11, are bells that can be put anywhere in the middle.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| low gain | -18.0 dB to +18.0 dB | How much louder or quieter everything below the low frequency is. |
| low freq | 30 Hz to 600 Hz | Where the lows end. |
| band 4 gain | -18.0 dB to +18.0 dB | How much louder or quieter the bell of band 4 is. |
| band 4 freq | 80 Hz to 3.00 kHz | The middle of the bell of band 4. |
| band 4 width | 0.2 octaves to 4.0 octaves | How wide the bell of band 4 is, in octaves. |
| band 8 gain | -18.0 dB to +18.0 dB | How much louder or quieter the bell of band 8 is. |
| band 8 freq | 500 Hz to 12.00 kHz | The middle of the bell of band 8. |
| band 8 width | 0.2 octaves to 4.0 octaves | How wide the bell of band 8 is, in octaves. |
| high gain | -18.0 dB to +18.0 dB | How much louder or quieter everything above the high frequency is. |
| high freq | 1.50 kHz to 18.00 kHz | Where the highs start. |
| volume | -24.0 dB to +12.0 dB | Makes up for what the bands added or took away. |
| band 6 gain | -18.0 dB to +18.0 dB | How much louder or quieter the bell of band 6 is. |
| band 6 freq | 200 Hz to 6.00 kHz | The middle of the bell of band 6. |
| band 6 width | 0.2 octaves to 4.0 octaves | How wide the bell of band 6 is, in octaves. |
| band 10 gain | -18.0 dB to +18.0 dB | How much louder or quieter the bell of band 10 is. |
| band 10 freq | 1.00 kHz to 16.00 kHz | The middle of the bell of band 10. |
| band 10 width | 0.2 octaves to 4.0 octaves | How wide the bell of band 10 is, in octaves. |
| band 2 gain | -18.0 dB to +18.0 dB | How much louder or quieter the bell of band 2 is. |
| band 2 freq | 32 Hz to 1.20 kHz | The middle of the bell of band 2. |
| band 2 width | 0.2 octaves to 4.0 octaves | How wide the bell of band 2 is, in octaves. |
| band 3 gain | -18.0 dB to +18.0 dB | How much louder or quieter the bell of band 3 is. |
| band 3 freq | 50 Hz to 2.00 kHz | The middle of the bell of band 3. |
| band 3 width | 0.2 octaves to 4.0 octaves | How wide the bell of band 3 is, in octaves. |
| band 5 gain | -18.0 dB to +18.0 dB | How much louder or quieter the bell of band 5 is. |
| band 5 freq | 125 Hz to 4.50 kHz | The middle of the bell of band 5. |
| band 5 width | 0.2 octaves to 4.0 octaves | How wide the bell of band 5 is, in octaves. |
| band 7 gain | -18.0 dB to +18.0 dB | How much louder or quieter the bell of band 7 is. |
| band 7 freq | 320 Hz to 9.00 kHz | The middle of the bell of band 7. |
| band 7 width | 0.2 octaves to 4.0 octaves | How wide the bell of band 7 is, in octaves. |
| band 9 gain | -18.0 dB to +18.0 dB | How much louder or quieter the bell of band 9 is. |
| band 9 freq | 700 Hz to 14.00 kHz | The middle of the bell of band 9. |
| band 9 width | 0.2 octaves to 4.0 octaves | How wide the bell of band 9 is, in octaves. |
| band 11 gain | -18.0 dB to +18.0 dB | How much louder or quieter the bell of band 11 is. |
| band 11 freq | 1.25 kHz to 18.00 kHz | The middle of the bell of band 11. |
| band 11 width | 0.2 octaves to 4.0 octaves | How wide the bell of band 11 is, in octaves. |

#### Notch filter

Takes a narrow band out of the sound and leaves the rest as it was. Use it to take out a hum or a tone that rings, or link a modulator to its frequency: the hole then moves through the sound.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| frequency | 20 Hz to 20.00 kHz | The frequency that is taken out. |
| width | 0.0 octaves to 4.0 octaves | How wide the notch is: at half this far to each side of the frequency, the sound is 3 dB down. |
| depth | +0.0 dB to +60.0 dB | How much the notch takes off at its frequency. At 0 it takes off nothing. |
| notches | 1 to 8 | How many notches there are. The second is at twice the frequency, the third at three times, and so on: the overtones of a hum. Each is as wide in Hz as the first. |
| spread | -24 semitones to +24 semitones | How far the notches of the right side are above those of the left, or below them. |
| mix | 0 % to 100 % | The balance of the sound as it came in and the sound with the notches: 1 is only the notches. |

### Delay and reverb

#### Delay

Repeats the sound after a time, each repeat quieter than the last. It has five characters that are switched on one by one, and any of them can be on together: tape, digital, dub, duck and reverse. Tape, digital and dub work on the sound each time it goes round, so each repeat has more of them than the last.

Inputs: in, key. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| time | 1.0 ms to 4.00 s | How long after the sound each repeat comes. |
| feedback | 0 % to 95 % | How much of each repeat is fed back in to make the next. More gives more repeats. |
| high cut | 200 Hz to 20.00 kHz | Takes the high end off the repeats, so that each is duller than the last. |
| ping pong | off, on | On: the repeats go from one side to the other. |
| mix | 0 % to 100 % | The balance of the sound and its repeats: 0 is only the sound, 1 only the repeats. |
| tape | off, on | On: the repeats are worn as tape wears a sound. |
| tape wear | 0 % to 100 % | How much each repeat is worn: the high end goes dull and the loud parts are squashed. |
| tape wobble | 0 % to 100 % | How much the pitch of the repeats wobbles. |
| digital | off, on | On: the repeats break up as in a digital machine that is failing. |
| digital glitch | 0 % to 100 % | How much each repeat breaks up: fewer bits, a lower rate, and small pieces that stutter, drop out or come twice. |
| dub | off, on | On: each repeat is duller and wetter than the last, as in dub. |
| dub duller | 0 % to 100 % | How much duller each repeat is than the last. |
| dub wetter | 0 % to 100 % | How much more each repeat is smeared than the last, as by a little reverb. |
| duck | off, on | On: the repeats are turned down while there is sound, and come up in the gaps. |
| duck amount | 0 % to 100 % | How far the repeats are turned down. |
| duck release | 20 ms to 2.00 s | How quickly the repeats come back up when the sound stops. |
| duck listens to | in, key | In: the repeats duck under the sound that is repeated. Key: under the sound at the key input (the small port on the left, marked KEY). |
| reverse | off, on | On: each repeat is played backwards. |
| reverse amount | 0 % to 100 % | The balance of the repeats played forwards and backwards: 1 is only backwards. |

#### Reverb

Puts the sound in a space. The type says what kind of space: a room, a chamber, a hall, a metal plate or a spring. Three are not real places: a cloud is a huge slow wash, a shimmer climbs an octave as it rings, and a bloom swells up after the note. A dungeon is dark: its top dies away and its low end rings on. A cavern is far bigger than a hall, and its echoes wander from side to side.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| decay | 100 ms to 20.00 s | How long the space rings. In a dungeon, how long the top takes to die away: the low end rings four times as long. |
| damping | 0 % to 100 % | How quickly the high end dies away in the space. In a dungeon, how far down the top has died away after the decay time. |
| pre-delay | 0.0 ms to 250 ms | How long after the sound the space starts to answer. |
| width | 0 % to 100 % | How wide the space is from left to right: 0 is mono. |
| mix | 0 % to 100 % | The balance of the sound and the space: 0 is only the sound, 1 only the space. |
| type | room, chamber, hall, plate, spring, cloud, shimmer, bloom, dungeon, cavern | The kind of space. Changing it fades from one to the other. |
| size | 0 % to 100 % | How big the space is, for its type: in the middle it is as big as such a space usually is. |
| low cut | 20 Hz to 1.00 kHz | Keeps the low end of the sound out of the space. At the bottom, nothing is kept out. |
| movement | 0 % to 100 % | How much the space moves: its echoes get a little longer and shorter all the time. In a cavern, also how fast its echoes wander from side to side. |
| character | 0 % to 100 % | The thing that belongs to the type. Spring: how much it drips. Shimmer: how much is fed back an octave higher. Bloom: how long it takes to swell. Cloud: how smeared it is. Dungeon and cavern: how much the sub-bass swells after the sound, and how loud the rumble is that swells with it for any sound. The others: how strong the first reflections are. |

### Drive

#### Distortion

Pushes the sound into a shape that clips it, for grit and for edge.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| drive | 0 % to 100 % | How hard the sound is pushed into the shape: from not at all to 48 dB louder. |
| type | soft, hard, fold | Soft rounds the peaks off, hard cuts them flat, and fold bends them back on themselves. |
| high cut | 200 Hz to 20.00 kHz | Takes the high end off what comes out. |
| volume | -36.0 dB to +6.0 dB | How loud what comes out is. Drive makes it louder: this brings it back. |
| mix | 0 % to 100 % | The balance of the clean sound and the driven one: 1 is only the driven one. |

#### Fuzz

A thick fuzz that holds a note up as it dies away, after the fuzz pedals of guitarists. It adds none of the fizz that plain clipping does.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| sustain | 0 % to 100 % | How hard the sound is pushed. More gives a thicker fuzz and a note that holds for longer. |
| tone | 0 % to 100 % | From dark at the bottom to bright at the top. In the middle, the middle of the sound is scooped out. |
| volume | -36.0 dB to +6.0 dB | How loud what comes out is. |

#### Overdrive

The soft clipping of a valve amplifier pushed hard. A quiet sound stays nearly clean and a loud one is driven, so it answers to how hard it is played. It adds none of the fizz that plain clipping does.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| drive | 0 % to 100 % | How hard the sound is pushed. Turned up, less of the bass is driven and the middle stands out, as with the overdrive pedals of guitarists. |
| high cut | 500 Hz to 16.00 kHz | Takes the high end off what comes out. |
| volume | -36.0 dB to +6.0 dB | How loud what comes out is. |

#### Waveshaper

Bends the wave of a sound along a curve, which adds overtones to it. The type is the curve. The louder the sound and the higher the drive, the more of the curve the sound reaches, so most types change a loud sound more than a quiet one.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| drive | 0 % to 100 % | How hard the sound is pushed into the curve: from not at all to 48 dB louder. |
| type | soft, fold, rectify, harmonic, dead zone | The curve. Soft leans towards a ceiling. Fold turns back from the ceiling. Rectify takes the lower half of the wave away or turns it up. Harmonic turns a full-level tone into one of its overtones. Dead zone lets nothing through that is quiet. |
| shape | 0 % to 100 % | The thing that belongs to the type. Soft: how sharp the bend is, up to a flat cut. Fold: how round the turns are. Rectify: half way the lower half is gone, and right up it is turned up, which sounds an octave higher. Harmonic: which overtone, from the second to the eighth. Dead zone: how wide the zone is. |
| bias | -100 % to 100 % | Moves the sound up or down the curve, so that the two halves of the wave are bent unevenly. That adds the even overtones, which most curves do not give by themselves. |
| high cut | 200 Hz to 20.00 kHz | Takes the high end off what comes out. |
| mix | 0 % to 100 % | The balance of the clean sound and the bent one: 1 is only the bent one. |
| volume | -36.0 dB to +6.0 dB | How loud the bent sound is. Drive makes it louder: this brings it back. |

#### Lo-fi

Makes a sound worse in the ways that old machines do. A new one is a cassette in fair condition. The settings are in four groups, and each group can be turned right off: the speed of the tape, the tape itself, the noises, and the digital part of an old sampler. The noises are heard only while a sound comes in, and for half a second after it.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| wow | 0.0 cents to 50.0 cents | How far the slow change of the tape speed moves the pitch up and down. At 0 there is none. |
| wow rate | 0.100 Hz to 5.00 Hz | How fast the wow goes round. A record that is not flat gives 0.55 Hz. |
| flutter | 0.0 cents to 20.0 cents | How far the fast change of the tape speed moves the pitch. It makes a sound rough and unsure. |
| flutter rate | 4 Hz to 30 Hz | How fast the flutter goes round. |
| random | 0 % to 100 % | How uneven the wow and the flutter are. At 0 they go round evenly, as a machine does that is bent. Right up they wander, as a worn machine does. |
| drive | 0 % to 100 % | How hard the sound is pushed onto the tape. The tape rounds the peaks off, the high end first. At 0 it changes nothing. A sound at half level stays as loud as it was. |
| head bump | +0.0 dB to +6.0 dB | The lift in the low end that the head of a tape machine gives, around 80 Hz. |
| low cut | 20 Hz to 500 Hz | Takes the low end off, below this frequency. A telephone has 300 Hz. |
| high cut | 1.00 kHz to 20.00 kHz | Takes the high end off, above this frequency. A cassette has 10 kHz, a telephone 3.4 kHz. |
| dropouts | 0 % to 100 % | How often the tape loses the sound for a moment, and how much of it: the sound dips and goes dull. Right up there are two in a second, of up to 20 dB. |
| hiss | -inf dB to -20.0 dB | How loud the hiss of the tape is. Right down there is none. |
| crackle | 0 % to 100 % | How many crackles and pops of a record there are, and how loud they are. |
| hum | -inf dB to -20.0 dB | How loud the hum of the mains is. Right down there is none. |
| mains | 50 Hz, 60 Hz | The pitch of the hum: 50 Hz in Europe and most of the world, 60 Hz in the Americas. |
| bits | 4 to 16 | How many bits the digital part keeps. An old sampler has 12. At 16 nothing is heard of it. |
| sample rate | 1.00 kHz to 48.00 kHz | How many times in a second the digital part takes the sound. An old sampler has about 26 kHz. Nothing smooths the steps, so they ring high above the sound. |
| stereo | 0 % to 100 % | How different the two sides are: the wow and the flutter of the right side run behind those of the left, and each side has more of its own noise. At 0 a sound with both sides the same stays so. |
| mix | 0 % to 100 % | The balance of the sound as it came in and the worse one: 1 is only the worse one. Between the two, the wow sweeps against the clean sound, as a flanger does. |

#### Feedbacker

The feedback of a guitar amplifier that is turned up loud. It does not feed its output back. It listens for the strongest tones of the input, and a tone of its own starts to ring at an overtone of each: the feedback tone. That tone grows, holds at one level however loud the input is, and dies away when the input has stopped. The input and the feedback tone then go through a tube stage together. Drag the dot in the pad: across goes from the input alone to the feedback tone alone, and up is how strong the feedback is. Hold the button for feedback at once. It works best straight after the source, and before a delay or a reverb.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| ride | 0 % to 100 % | What is heard: the input alone at 0 %, the feedback tone alone at 100 %, and both in between. In the pad this is left to right. The feedback goes on ringing while it is not heard. |
| feedback | 0 % to 100 % | How strong the feedback is. Under 50 % a tone of the input is only held for longer. Over 50 % the feedback tone holds itself for as long as the input goes on, and is louder and has more edge the further up this is. In the pad this is bottom to top. |
| swell | off, on | On while the button is held: the feedback is strong whatever its setting is, and it does not die away. Let go, it is as its settings say. |
| onset | 20 ms to 8.00 s | How long the feedback takes to come once a tone is heard. |
| damping | 0 % to 100 % | How fast the feedback dies away once the input has stopped. At 100 % it is gone in a third of a second, and at 50 % in about three seconds. At 0 % it does not die away: with the feedback over 50 % the tone goes on until a new sound comes in, or this is turned up. |
| overtone | auto, note, octave, octave + fifth, 2 octaves, 2 octaves + 3rd | Which overtone of a tone rings. Auto takes the one that is nearest to the voice: a low note then rings on an overtone and a high note on itself. The others are the note itself and the overtones above it. |
| voice | 150 Hz to 4.00 kHz | The frequency that the feedback likes best. A tone rings strongest here, and less the further from here it is. |
| width | 0.5 octaves to 4.0 octaves | How wide the voice is. Narrow, only tones close to the voice ring. Wide, tones far from it ring too. |
| tones | 1, 2, 3 | How many tones of the input can ring at once. With more than one, a chord gives a chord of feedback. With one, one note of the chord rings. |
| warmth | 0 % to 100 % | How warm the tube stage is: its curve leans so that it adds the octave, it gives way under a loud sound and comes back, the top of the sound is taken off and its body is lifted. |
| drive | 0 % to 100 % | How hard the input and the feedback tone are pushed into the tube stage. At 0 % a quiet sound comes through as it was. |
| volume | -36.0 dB to +6.0 dB | How loud what comes out is. |
| threshold | -inf dB to -12.0 dB | How loud the input must be for feedback to start. Under this the input feeds nothing, and what rings starts to die away. |

#### Bit crusher

Makes a sound rough and digital, like an early sampler or a games console.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| bits | 1 to 16 | How many bits each reading of the sound has. Fewer is rougher and noisier. |
| rate | 200 Hz to 48.00 kHz | How many readings of the sound are taken in a second. Fewer is duller, with a metallic ring. |
| mix | 0 % to 100 % | The balance of the sound and the crushed sound: 0 is only the sound. |

### Modulation effects

#### Chorus

Thickens a sound: a copy of it is played a little late, by a time that drifts, so that its pitch wavers against the sound itself.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| rate | 0.050 Hz to 10.00 Hz | How fast the copy drifts back and forth. |
| depth | 0.0 ms to 10 ms | How far it drifts: more wavers the pitch more. |
| delay | 5.0 ms to 40 ms | How late the copy is at the middle of its drift. |
| spread | 0 % to 100 % | How far apart the two sides drift: 0 is together, 1 is opposite ways. More is wider. |
| mix | 0 % to 100 % | The balance of the sound and its copy: 0 is only the sound, 1 only the copy. |

#### Flanger

A sweeping, hollow sound like a jet passing: a copy of the sound a short time late is mixed with it, and the time sweeps.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| rate | 0.020 Hz to 10.00 Hz | How fast the sweep goes back and forth. |
| depth | 0 % to 100 % | How far the sweep goes: at 1, from the delay time down to nothing. |
| delay | 0.2 ms to 10 ms | The longest the copy is late. Longer is a lower, deeper sweep. |
| feedback | -95 % to 95 % | How much of the copy is fed back in, which sharpens the sweep. Below 0 it is hollower. |
| spread | 0 % to 100 % | How far apart the two sides sweep: 0 is together, 1 is opposite ways. |
| mix | 0 % to 100 % | The balance of the sound and its copy. The sweep is deepest at a half. |

#### Phaser

A slow, swirling sweep: two notches are cut in the sound and move up and down together.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| rate | 0.020 Hz to 10.00 Hz | How fast the notches sweep up and down. |
| depth | 0.0 octaves to 4.0 octaves | How far they sweep, in octaves. |
| centre | 100 Hz to 5.00 kHz | The middle of the sweep. |
| feedback | 0 % to 95 % | How much of what comes out is fed back in, which makes the sweep ring. |
| spread | 0 % to 100 % | How far apart the two sides sweep: 0 is together, 1 is opposite ways. |
| mix | 0 % to 100 % | The balance of the sound and its shifted copy. The notches are deepest at a half. |

#### Ring modulator

Multiplies the sound by a second wave, the carrier. A fast carrier gives the tones of bells and of metal, and a slow one makes a tremolo. The carrier is a wave inside the module, or the sound that is linked to the carrier input (the small port on the left, marked CARRIER).

Inputs: in, carrier. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| frequency | 0.100 Hz to 5.00 kHz | How fast the wave inside goes round, when it is set by Hz. |
| note | C--1 to G-9 | The note the wave inside plays, when it is set by note. |
| mix | 0 % to 100 % | The balance of the sound as it came in and the sound as it is multiplied: 1 is only the second. |
| set by | Hz, note | Whether the wave inside is set in Hz or as a note. |
| wave | sine, triangle, square | The shape of the wave inside. |
| carrier | wave, input | Wave: the carrier is the wave inside. Input: it is the sound at the carrier input. |

#### Vocoder

Makes one sound speak with the voice of another. It has two inputs, and each has its name on the box. Link the sound that speaks to the voice input: a voice, or a drum loop. Link the sound that is to speak to the carrier input: a chord of a synth, a pad, a noise. The module cuts both into bands, from low to high. Each band of the carrier is heard as loud as the voice is in that band, so the carrier gets the vowels and the rhythm of the voice and keeps its own notes. A carrier with many overtones speaks most clearly: a saw, not a sine. With nothing linked to the carrier input, a wave inside the module is the carrier. Other vocoders call the voice the modulator.

Inputs: voice, carrier. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| bands | 4 to 40 | How many bands the sound is cut into. With few the voice is coarse, as a robot of an old film. With many it is smooth, and the words are clearer. Sixteen is the sound of the classic machines. |
| bands low | 40 Hz to 500 Hz | Where the lowest band starts. Raise it to keep the boom of a voice out. |
| bands high | 2.00 kHz to 16.00 kHz | Where the highest band ends. Lower it for a darker and older sound. |
| bands width | 0.2 x to 2.0 x | How wide a band is, as so many times the room it has. Under 1 the bands are narrow: they ring and whistle. Over 1 they lie over each other and the sound is soft. |
| formant | -12 semitones to +12 semitones | Moves the bands of the voice up or down against the bands of the carrier. Up, the voice is that of a smaller mouth. Down, of a larger one. The notes do not change. |
| spread | 0 % to 100 % | Puts every second band more to the left, and the others more to the right. At 0 the bands are where the carrier is. |
| attack | 0.5 ms to 200 ms | How fast a band opens when the voice gets louder in it. Short is clear. A low band is never faster than two turns of its own wave. |
| release | 5.0 ms to 5.00 s | How fast a band closes when the voice gets quieter in it. Short is clear and can be rough. Long smears the words into each other, as a pad. |
| threshold | -inf dB to -20.0 dB | A band is closed while the voice is quieter than this in it. Raise it to keep breath and noise between the words from opening the bands. |
| freeze | off, on | On: every band stays as open as it is, whatever the voice does. The carrier holds the vowel of that moment. |
| emphasis | +0.0 dB to +12.0 dB | Lifts the highs of the voice before the bands listen to it. A voice has far less in its highs than in its lows, so without this the high bands open only a little. More is brighter, and the words are clearer. |
| sibilance | 0 % to 100 % | A hiss that is put into the high bands of the carrier, so that s, t and f of the voice are heard also with a carrier that has no highs. |
| highs | 0 % to 100 % | How much of the voice itself is heard above the highest band: its own s and t, as they are. |
| carrier wave | saw, square, noise | The wave inside, which is the carrier while nothing is linked to the carrier input: a saw, a square, or noise for a whisper. |
| carrier note | C--1 to G-9 | The note of the wave inside. |
| mix | 0 % to 100 % | The balance of the voice as it came in and the carrier that speaks: 1 is only the second. |
| volume | -24.0 dB to +24.0 dB | How loud the module is. |

#### Pitch shifter

Moves the pitch of the sound up or down, by as much as two octaves. The amount can be swept while the sound plays. With the mix part of the way down, the moved sound sits beside the sound as it came in, as a harmony.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| pitch | -24 semitones to +24 semitones | How far the pitch is moved, in semitones. 12 is an octave up. |
| fine | -100 cents to +100 cents | Moves the pitch a little further, in hundredths of a semitone. |
| mix | 0 % to 100 % | The balance of the sound as it came in and the moved sound: 1 is only the moved sound. |

#### Stereo spread

Makes a sound wider. It adds a difference between the left and the right that the sound did not have, so it also widens a sound that is the same on both sides. With the types diffuse, delay and detune, the two sides added to one (mono) give the sound as it was.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| spread | 0 % to 100 % | How much of the made-up difference is added. At 0 there is none. |
| width | 0 % to 200 % | How loud the difference is that the sound has between its sides as it comes in. 0 is mono, 1 leaves it as it is, and 2 doubles it. |
| type | diffuse, delay, detune, Haas | What the difference is made from. Diffuse: a copy of the sound that is smeared in time. Delay: a late copy, which sounds more hollow. Detune: a late copy at a pitch a little higher, which moves. Haas: the right side is late. That is the widest, but the two sides added to one do not give the sound as it was. |
| delay | 1.0 ms to 40 ms | How late the copy is, or how long it is smeared. With Haas, how late the right side is. |
| detune | 0.0 cents to 25.0 cents | How much higher the pitch of the copy is. Only the type detune uses it. |
| mono below | 20 Hz to 500 Hz | Below this frequency the two sides are the same, so that the bass stays in the middle. |
| side high gain | -12.0 dB to +12.0 dB | Makes the highs of the difference louder or quieter. Louder highs at the sides sound more open. |

### Live effects

#### Beat repeat

Repeats a short piece of the sound, in time with the beat, for as long as its button is held. The piece is the one that is playing when the button is pressed: it plays to its end, and then it comes again and again. When the button is let go, it passes the sound on as it comes in. A button in the controller editor, a pad of the MIDI hardware or a column of a pattern can hold it too. Change the length of the piece while it repeats for a roll that gets faster.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| repeat | off, on | On while the button is held: the piece is repeated. Off: the sound passes through untouched. |
| piece | 10 ms to 4.00 s | How long the piece is. Hold it in beats to keep it in time with the song: a new beat repeat does, with a quarter of a beat. |
| fade | 0 % to 100 % | How much quieter each repeat is than the last. At the bottom they are all as loud. |

#### Tape stop

Slows the sound down until it stops, and its pitch falls with it, like a turntable that is switched off. It stops while its button is held, and starts again when the button is let go. A click with Shift leaves the button down. A button in the controller editor, a pad of the MIDI hardware or a column of a pattern can hold it too. Put the module on the main output to stop the whole song.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| stop | off, on | On while the button is held: the sound slows down and stops. Off: it starts again. |
| slow down | 10 ms to 4.00 s | How long it takes to stop. A new tape stop holds this in beats: one beat. |
| start up | 1.0 ms to 4.00 s | How long it takes to get back to full speed. At the bottom the sound is back at once. A slow start ends with a short jump forwards, to where the sound has got to. |

#### Glitch

Keeps the last few beats of the sound. By chance, it plays small pieces of them again in place of the sound as it comes in, so the pieces come in the wrong order. While the song plays, the choices are the same each time it gets to the same place. Move the chance from a pattern, a modulator or a controller to bring it in and out. To play one piece again and again, use the beat repeat.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| buffer | 50 ms to 8.00 s | How far back it can reach for a piece. A new glitch holds this in beats: four of them. |
| piece | 10 ms to 2.00 s | How long each piece is. A new glitch holds this in beats: a quarter of one. The pieces then start on the beat. |
| chance | 0 % to 100 % | How likely each piece is to be replaced. At the bottom the sound passes through untouched. At the top every piece is replaced. |

#### Effects loop

Sends a sound out through other modules and mixes what comes back with it. It has two ways round. The main way is for the effects that are mixed in: link the output "main send" to the first effect, and the last effect to the input "main return". The dry way is for effects on the dry sound itself: link the output "dry send" to the first of them, and the last to the input "dry return". With no link to "dry return", the dry sound is the sound as it came in. On its box in the graph, the ways are the rings under the box: "DRY FX" at the left and "MAIN FX" at the right. At each, the arrow at the send points away from the box, and the arrow at the return points to it. These are the only places where links can go round in a loop. Drag the dot in the pad: across fades from input A to input B, and up fades from the dry sound to what comes back from the main effects. With one input linked, across is its volume. Hold the button to cut the input and hear only what comes back from the main effects: an echo or a reverb then rings out alone. The output is one chunk of 64 frames late, and the program lines the other sounds up with it.

Inputs: in a, in b, main return, dry return. Outputs: out, main send, dry send.

| Setting | Values | What it does |
|---|---|---|
| a/b | 0 % to 100 % | Which input is heard and sent out: input A at 0 %, input B at 100 %, and both in between. With only one input linked it is the volume of that input. In the pad this is left to right. |
| dry/wet | 0 % to 100 % | How much of the output is what comes back at the main return. At 0 % the output is the dry sound alone: the sound as it came in or, with a link to the dry return, what comes back there. At 100 % it is only what comes back at the main return. In the pad this is bottom to top. |
| cut/fx | off, on | On while the button is held: nothing new is sent to the main effects, and the output is only what comes back from them. The dry sound still goes out by the dry send, so its effects go on as they were. The button does not move the other two settings, so they can be changed while it is held, for when it is let go. |

### Note effects

#### Arpeggiator

Turns the notes that are held into a run of single notes, one after another. It makes no sound: draw a note link from it to the module it is to play, or to several. Play it from its own pattern or from the keys.

Inputs: none. Outputs: none.

| Setting | Values | What it does |
|---|---|---|
| order | up, down, up and down, as played, random | The order of the run: from the lowest note up, from the highest down, up and then down, in the order the keys went down, or at random. |
| step | 20 ms to 2.00 s | How long it is from one note of the run to the next. A new arpeggiator holds this in beats, so the run keeps time with the song: a quarter of a beat is a sixteenth note. |
| octaves | 1 to 4 | How many octaves the run goes over: after the notes that are held come the same notes an octave up. |
| length | 5 % to 100 % | How long each note lasts, as a part of the step: 1 is all of it, so that one note runs into the next. |
| hold | off, on | With hold on, the run goes on after the keys are let go, until other keys go down or the song stops. |

#### Bouncing ball

Plays a note again and again as a ball bounces: each gap is shorter than the one before, until the ball rests. It makes no sound: draw a note link from it to the module it is to play, or to several. Play it from its own pattern or from the keys. Each key drops a ball of its own, and a key that is let go, or an OFF in a pattern, stops its ball.

Inputs: none. Outputs: none.

| Setting | Values | What it does |
|---|---|---|
| first gap | 20 ms to 4.00 s | How long it is from the first hit to the second. A new one holds this in beats, so the fall keeps time with the song: with the bounce at 0.75, the whole fall is four times this long. |
| bounce | 30 % to 98 % | How much of each gap the next gap is. Near 1 is a ball that bounces well, with many hits. Lower is a dead ball, with few. |
| shortest gap | 5.0 ms to 500 ms | The limit: a gap that would be shorter than this is not played. |
| loop | off, on | Off: at the limit the ball rests, and no more notes come. On: at the limit the ball goes back, with each gap longer than the one before, to the first gap. Then it comes down again, and so on until the key is let go. |
| fade | 0 % to 100 % | How much quieter the hits get as the gaps get shorter. 0 is not at all. At 1 a hit is as much quieter as its gap is shorter than the first. |
| length | 5 % to 100 % | How long each note lasts, as a part of its gap: 1 is all of it. |

#### Chord generator

Plays a chord for each note it is played. It makes no sound: draw a note link from it to the module it is to play, or to several. Play it from its own pattern or from the keys. The note that is played is the root of the chord. The chord is the same for every note: it does not follow the key or the chords of the song.

Inputs: none. Outputs: none.

| Setting | Values | What it does |
|---|---|---|
| chord | major, minor, diminished, augmented, sus 2, sus 4, major 7th, minor 7th, 7th, fifth, octave | Which chord is built on each note. |
| inversion | root, first, second, third | Which note of the chord is the lowest. Root: the note that is played. First: the note that is played goes up an octave, so the next note of the chord is the lowest. Second and third take up one more note each. |

### Utility

#### Stereo width

Makes a stereo sound narrower or wider, and moves it between left and right.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| width | 0 % to 200 % | 0 is mono: both sides the same. 1 leaves the sound as it is. Above 1, what differs between the sides is made louder. |
| pan | -100 % to 100 % | Turns one side down: -1 leaves only the left, 1 only the right. |

#### Mixer

Mixes up to four sounds into one, each at its own level. Drop a link on one of its four inputs.

Inputs: in 1, in 2, in 3, in 4. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| volume 1 | -inf dB to +6.0 dB | How loud the sound at input 1 is in the mix. All the way down it is silent. |
| volume 2 | -inf dB to +6.0 dB | How loud the sound at input 2 is in the mix. All the way down it is silent. |
| volume 3 | -inf dB to +6.0 dB | How loud the sound at input 3 is in the mix. All the way down it is silent. |
| volume 4 | -inf dB to +6.0 dB | How loud the sound at input 4 is in the mix. All the way down it is silent. |
| volume | -inf dB to +6.0 dB | How loud the mix is. |

#### Splitter

Puts one sound out four times, each copy at its own level. Drag a link from one of its four outputs.

Inputs: in. Outputs: out 1, out 2, out 3, out 4.

| Setting | Values | What it does |
|---|---|---|
| volume 1 | -inf dB to +6.0 dB | How loud the sound leaves output 1. All the way down it is silent. |
| volume 2 | -inf dB to +6.0 dB | How loud the sound leaves output 2. All the way down it is silent. |
| volume 3 | -inf dB to +6.0 dB | How loud the sound leaves output 3. All the way down it is silent. |
| volume 4 | -inf dB to +6.0 dB | How loud the sound leaves output 4. All the way down it is silent. |

#### Routing matrix

Sends each of eight sounds to any of four places, each at its own level. A change fades in a moment. When a sound is moved away from an effect, the echoes of the effect ring on. The grid can be saved to eight numbered slots, and slot selects the one that plays: a pattern or a controller then changes where every sound goes in one step.

Inputs: in 1, in 2, in 3, in 4, in 5, in 6, in 7, in 8. Outputs: out A, out B, out C, out D.

| Setting | Values | What it does |
|---|---|---|
| 1 to A | 0.0 % to 100.0 % | How much of input 1 goes to output A. |
| 1 to B | 0.0 % to 100.0 % | How much of input 1 goes to output B. |
| 1 to C | 0.0 % to 100.0 % | How much of input 1 goes to output C. |
| 1 to D | 0.0 % to 100.0 % | How much of input 1 goes to output D. |
| 2 to A | 0.0 % to 100.0 % | How much of input 2 goes to output A. |
| 2 to B | 0.0 % to 100.0 % | How much of input 2 goes to output B. |
| 2 to C | 0.0 % to 100.0 % | How much of input 2 goes to output C. |
| 2 to D | 0.0 % to 100.0 % | How much of input 2 goes to output D. |
| 3 to A | 0.0 % to 100.0 % | How much of input 3 goes to output A. |
| 3 to B | 0.0 % to 100.0 % | How much of input 3 goes to output B. |
| 3 to C | 0.0 % to 100.0 % | How much of input 3 goes to output C. |
| 3 to D | 0.0 % to 100.0 % | How much of input 3 goes to output D. |
| 4 to A | 0.0 % to 100.0 % | How much of input 4 goes to output A. |
| 4 to B | 0.0 % to 100.0 % | How much of input 4 goes to output B. |
| 4 to C | 0.0 % to 100.0 % | How much of input 4 goes to output C. |
| 4 to D | 0.0 % to 100.0 % | How much of input 4 goes to output D. |
| 5 to A | 0.0 % to 100.0 % | How much of input 5 goes to output A. |
| 5 to B | 0.0 % to 100.0 % | How much of input 5 goes to output B. |
| 5 to C | 0.0 % to 100.0 % | How much of input 5 goes to output C. |
| 5 to D | 0.0 % to 100.0 % | How much of input 5 goes to output D. |
| 6 to A | 0.0 % to 100.0 % | How much of input 6 goes to output A. |
| 6 to B | 0.0 % to 100.0 % | How much of input 6 goes to output B. |
| 6 to C | 0.0 % to 100.0 % | How much of input 6 goes to output C. |
| 6 to D | 0.0 % to 100.0 % | How much of input 6 goes to output D. |
| 7 to A | 0.0 % to 100.0 % | How much of input 7 goes to output A. |
| 7 to B | 0.0 % to 100.0 % | How much of input 7 goes to output B. |
| 7 to C | 0.0 % to 100.0 % | How much of input 7 goes to output C. |
| 7 to D | 0.0 % to 100.0 % | How much of input 7 goes to output D. |
| 8 to A | 0.0 % to 100.0 % | How much of input 8 goes to output A. |
| 8 to B | 0.0 % to 100.0 % | How much of input 8 goes to output B. |
| 8 to C | 0.0 % to 100.0 % | How much of input 8 goes to output C. |
| 8 to D | 0.0 % to 100.0 % | How much of input 8 goes to output D. |
| slot | off, 1, 2, 3, 4, 5, 6, 7, 8 | Which saved slot plays in the place of the grid. At off the grid plays as it is set. An empty slot changes nothing. |

### Modulators

#### LFO

A slow wave that goes round and round. Drag from its output to a knob of another module, and the knob moves with the wave. One LFO can move many knobs, each by its own amount. In a pattern of its own, lines can be drawn for its settings: they follow the lines while the pattern plays.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| cycle | 1.0 ms to 60.00 s | How long one turn of the wave takes. Hold it in beats to keep it in time with the song. |
| wave | sine, triangle, saw, square, pulse, random | The shape of the wave. Sine, triangle and saw start in the middle and go up first. Square and pulse are at the top and then at the bottom. Random is a new value by chance each turn. |
| depth | 0 % to 100 % | How far the wave swings. At the bottom it moves nothing. |
| phase | song, free | Song: while the song plays, the wave is at the same place whenever the song is, so it sounds the same each time. Free: it runs on, whatever the song does. |
| width | 2 % to 98 % | For the pulse: how much of each turn it spends at the top, from a short blip to nearly all of it. |
| smooth | 0 % to 100 % | For the random wave: how much of each turn is spent gliding to the new value. At the bottom it jumps. |

#### ADSR envelope

A shape that each note starts: it rises, falls back to a level, stays there while the note is held, and dies away when the note is let go. Drag from its output to a knob, and the knob moves with the shape. To have the notes of another module start it, draw a note link to it from that module. It can have a pattern of its own too, and the note keys play it. Switch on inverse to push a knob down: with the notes of a synth, and a link to the cutoff of a filter on the drums, the drums get duller at each note, and make room for it. Switch on fixed release to give every note the same length: the shape then dies away a set time after each note starts, however long the note is held.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| attack | 0.1 ms to 5.00 s | How long it takes to rise to the top when a note starts. |
| decay | 1.0 ms to 10.00 s | How long it takes to fall from the top to the sustain level. |
| sustain | 0 % to 100 % | The level it stays at for as long as a note is held. |
| release | 1.0 ms to 10.00 s | How long it takes to die away after the last note is let go. |
| depth | 0 % to 100 % | How far the shape goes. At the bottom it moves nothing. |
| inverse | off, on | On turns the shape upside down: a note moves the knob down from where it is set, and not up. |
| fixed release | off, on | On gives every note the same length: the shape does not wait for the note to be let go, and starts to die away when the time of release after is over. |
| release after | 0.0 ms to 1.00 s | With fixed release on: how long after the start of a note the shape starts to die away. A time shorter than the attack cuts the attack short. |

#### Step sequencer

A row of values that it steps along, one after another and round again. Drag from its output to a knob, and the knob goes to each value in turn. Set the values with the sliders of its full view: a value above the middle moves the knob up, and one below it moves the knob down.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| step | 10 ms to 10.00 s | How long each step lasts. A new step sequencer holds this in beats, so it keeps time with the song: a quarter of a beat is a sixteenth note. |
| steps | 1 to 16 | How many of the values it uses before it goes round: the first so many. |
| smooth | 0 % to 100 % | How much of each step is spent gliding from the value before. At the bottom it jumps. |
| depth | 0 % to 100 % | How far the values go. At the bottom it moves nothing. |
| phase | song, free | Song: while the song plays, it is on the same step whenever the song is at the same place. Free: it runs on, whatever the song does. |
| 1 | -100 % to 100 % | The value of step 1. |
| 2 | -100 % to 100 % | The value of step 2. |
| 3 | -100 % to 100 % | The value of step 3. |
| 4 | -100 % to 100 % | The value of step 4. |
| 5 | -100 % to 100 % | The value of step 5. |
| 6 | -100 % to 100 % | The value of step 6. |
| 7 | -100 % to 100 % | The value of step 7. |
| 8 | -100 % to 100 % | The value of step 8. |
| 9 | -100 % to 100 % | The value of step 9. |
| 10 | -100 % to 100 % | The value of step 10. |
| 11 | -100 % to 100 % | The value of step 11. |
| 12 | -100 % to 100 % | The value of step 12. |
| 13 | -100 % to 100 % | The value of step 13. |
| 14 | -100 % to 100 % | The value of step 14. |
| 15 | -100 % to 100 % | The value of step 15. |
| 16 | -100 % to 100 % | The value of step 16. |

#### Drawn curve

A line that you draw, which moves the knobs of other modules. Make a pattern for it and draw a line for its value: the pattern goes round, or a block of it lies across a part of the song. Then drag from its output to a knob. Where the line is above the middle the knob goes up, and where it is below the middle the knob goes down. One curve can move many knobs, each by its own amount.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| value | -100 % to 100 % | What it puts out. The line drawn in its pattern moves this while the pattern plays. |
| smooth | 0.1 ms to 1.00 s | How long it takes to get to a new value, so that a step in the line does not click. |

#### Follower

Follows the sound of another module: how loud it is, or how high it is. Link the module to its input, then drag from its output to a knob: the knob goes up when the sound gets louder, or higher, and back when it falls. Switch on inverse to push a knob down. The sound itself does not pass through. In a pattern of its own, lines can be drawn for its settings: they follow the lines while the pattern plays.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| gain | -24.0 dB to +24.0 dB | Turns the sound up or down before it is measured, for a quiet or a loud module. |
| attack | 0.1 ms to 500 ms | How quickly it goes up. |
| release | 1.0 ms to 5.00 s | How quickly it falls back. |
| reads | peak, RMS, tone | What it reads. Peak: the tops of the wave, which is quick and follows every hit. RMS: how loud the sound is over a moment, which is steadier and closer to how loud it seems. Tone: how high the strongest tone of the sound is. |
| low | 20 Hz to 20.00 kHz | For tone: the bottom of the range it listens in. A tone here gives nothing. |
| high | 20 Hz to 20.00 kHz | For tone: the top of the range. A tone here gives all the way up. What is outside the range is not heard. |
| inverse | off, on | On turns it upside down: the sound moves the knob down from where it is set, and not up. |

#### Level gate

On while another module is louder than a set level, and off while it is not. Link the module to its input, then drag from its output to a knob: the knob goes to the far end of its link while the gate is on. The sound itself does not pass through. In a pattern of its own, lines can be drawn for its settings: they follow the lines while the pattern plays.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| threshold | -inf dB to +0.0 dB | How loud the sound has to be for the gate to be on. |
| hold | 1.0 ms to 2.00 s | How long the gate stays on after the sound drops below the threshold. |
| smooth | 0.1 ms to 500 ms | How long it takes to go from off to on and back, so that what it moves does not click. |

#### Note to value

Turns notes into a value: how high each note is, or how hard it is played. Drag from its output to a knob. With a link to the cutoff of a filter, higher notes open the filter more. To have it read the notes of another module, draw a note link to it from that module. It can have a pattern of its own too, and the note keys play it. The value stays where the last note put it.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| reads | pitch, velocity | What it reads from a note: its pitch, or how hard it is played. |
| low note | C--1 to G-9 | For pitch: the note that puts the value at the bottom. |
| high note | C--1 to G-9 | For pitch: the note that puts the value at the top. |
| glide | 0.1 ms to 2.00 s | How long it takes to get from the value of one note to the value of the next. |

#### MIDI CC

Turns a knob of a MIDI device into a value that moves the knobs of other modules. Right click its value and choose "MIDI learn", then move the knob of the device: from then on the value follows it. Drag from the output to each knob that it is to move. Each link has a range and a curve of its own, so one knob of the device can open a filter and turn a reverb down at once.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| value | 0 % to 100 % | What it puts out: where the knob of the MIDI device is, from the bottom to the top. |
| smooth | 0.1 ms to 1.00 s | How long it takes to get to a new value, so that the steps of the device are not heard. |

#### Maths

Makes one value out of the values of two modulators. Drag from the output of one modulator to its a, and from another to its b. Then drag from its own output to a knob. Multiply lets one modulator set how far the other goes: an LFO times an envelope is a wobble that dies away.

Inputs: none. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| a | -100 % to 100 % | The first value. Leave it in the middle and have a modulator move it. |
| b | -100 % to 100 % | The second value. Leave it in the middle and have a modulator move it. |
| does | add, multiply, smallest, largest | What it does with the two: adds them, multiplies them, or puts out the smallest or the largest of them. What they add up to stops at the top and at the bottom. |

### Outputs

#### Sound card out

Sends what comes into it to the sound card. Every project has one.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| volume | -inf dB to +6.0 dB | How loud the whole project is. |

#### Group out

The output of a group: the connector on the right side of its frame. Link the modules of the group to it, and link it to what is outside the group. Every group has one, and it goes when the group does.

Inputs: in. Outputs: out.

#### Sample recorder

Records what comes into it, into a sample slot of another module. While the switch is on it records. When the switch goes off, the sample in the slot that was chosen is the recording. Link a sound to it, choose the slot under "Records into", and flick the switch: by hand, from a column of a pattern, or with a controller. A recording can be two minutes long.

Inputs: in. Outputs: none.

| Setting | Values | What it does |
|---|---|---|
| record | off, on | On: it records from here. Off: the recording ends, and the sample slot is overwritten with it. |

### Visualizers

#### Oscilloscope

Draws the wave of the sound that goes through it, and passes the sound on as it came in. Use it to see the shape of a wave, what an effect does to it, and whether it clips. Drag the corner of the box to make the picture larger.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| time | 1.0 ms to 1.00 s | How much time the picture shows, from its left edge to its right edge. |
| trigger | off, rising, falling | Off: the picture shows the newest sound. Rising or falling: the picture starts where the wave goes up or down through the trigger level, so that a steady tone stands still. |
| trigger level | -100 % to 100 % | The level that the wave goes through where the picture starts. A line marks it. |
| show | left and right, sum | Left and right: a wave for each side, the left over the right. Sum: one wave of both sides. |
| zoom | +0.0 dB to +48.0 dB | Makes the wave taller in the picture. The sound does not change. |
| freeze | off, on | On: the picture stays as it is. |

#### Spectrum

Draws how loud each frequency of the sound is, from 20 Hz at the left to 20 kHz at the right, and passes the sound on as it came in. Use it to see the balance of low and high, a tone that rings, or what a filter takes away. Point at the picture to read a frequency, its note and its level. Drag the corner of the box to make the picture larger.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| detail | low, medium, high | How much sound the picture is worked out from. High tells low notes apart, and follows fast changes less well. Low is the other way round. |
| tilt | +0.0 dB to +6.0 dB | Lifts the right side of the picture by this much for each octave above 1 kHz, and lowers the left side as much. Most music is then about level, so that a peak or a hole is easy to see. At 0 the picture shows the true levels. |
| fall | +6.0 dB to +120.0 dB | How fast the picture falls when the sound gets quieter, in dB for each second. |
| range | +30.0 dB to +120.0 dB | How far down from full level the picture reaches. |
| peaks | off, on | On: a line stays at the highest level that each frequency had. Turn it off and on to start again. |
| freeze | off, on | On: the picture stays as it is. |

#### Spectrogram

Draws the frequencies of the sound over time, and passes the sound on as it came in. Low frequencies are at the bottom and high ones at the top. The newest sound is at the right. A loud frequency is bright. Use it to see a sweep, the tail of a reverb, a hum, or where a sound rings. Drag the corner of the box to make the picture larger.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| detail | low, medium, high | How much sound each column is worked out from. High tells low notes apart, and smears fast changes. Low is the other way round. |
| time | 1.00 s to 60.00 s | How much time the picture shows, from its left edge to its right edge. |
| range | +30.0 dB to +120.0 dB | How far down from full level a frequency is still shown. |
| colours | fire, ice, rainbow, grey | The colours from quiet to loud. |
| freeze | off, on | On: the picture stays as it is. |

#### Stereo scope

Draws a dot for each moment of the sound: where it is between left and right. It passes the sound on as it came in. A mono sound is one upright line. A wide sound is a cloud. A line that lies flat is a sound that goes silent in mono. The bar under the picture says how alike the two sides are: 1 is the same on both, 0 is nothing in common, and under 0 the sides work against each other. The second bar says which side is louder. Drag the corner of the box to make the picture larger.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| show | centre and sides, left and right | Centre and sides: what both sides share goes up and down, and what differs between them goes left and right. Left and right: the left side goes across and the right side goes up. |
| glow | 20 ms to 2.00 s | How long a dot stays in the picture. |
| zoom | +0.0 dB to +48.0 dB | Makes the picture larger from its middle. The sound does not change. |
| freeze | off, on | On: the picture stays as it is. |

#### Sunburst

A picture to look at: rays round a ring. Each ray is one band of frequencies, and is as long as the band is loud. The low end is at the top, and the frequencies go up down both sides. The ring gets larger with each low hit. The module passes the sound on as it came in. Drag the corner of the box to make the picture larger.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| rays | 12 to 120 | How many rays each half of the ring has. |
| rate | 0.000 Hz to 1.00 Hz | How many times a second the ring turns round. At 0 it stands still. |
| pulse | 0 % to 100 % | How far the ring gets larger with the low end of the sound. |
| fall | +6.0 dB to +120.0 dB | How fast a ray gets shorter when its band gets quieter, in dB for each second. |
| colours | fire, ice, rainbow, grey | The colours of the rays, from the low end to the high end. |

#### Ridges

A picture to look at: lines one behind the other, like a row of hills. The newest line is in front, and each line moves back as new ones come. The module passes the sound on as it came in. Drag the corner of the box to make the picture larger.

Inputs: in. Outputs: out.

| Setting | Values | What it does |
|---|---|---|
| lines | 8 to 64 | How many lines the picture has. |
| time | 500 ms to 20.00 s | How long a line takes from the front to the back. |
| show | spectrum, wave | Spectrum: a line is high where a frequency is loud, low frequencies at the left. Wave: a line is the shape of the sound in that moment. |
| height | 0 % to 100 % | How high the hills are. |
| colours | fire, ice, rainbow, grey | The colours of the lines, from the front to the back. |

## Effects for every module

These go in an effect column of a pattern, whatever module plays it: a letter and a number of two digits in hexadecimal. The effects that a module adds are listed with the module.

| Effect | Name | What it does, and what its number means |
|---|---|---|
| `Q` | Delay | Plays the row late, by this many 256ths of a row: 80 is half a row. A note off or a cut is late too |
| `C` | Cut | Cuts the note off this many 256ths of a row after its row starts |
| `S` | Retrigger | Plays the note several times in its row, evenly spaced. The second digit is how many times: 2 to F, and 0 is 16. The first digit changes the volume each time: 0 keeps it, 1 to 5 make it softer, 6 is two thirds, 7 is half, 9 to D make it louder, E is one and a half times, F is twice. So S04 plays the note four times. Each time has the other effects of the row |
| `X` | Set panning | Puts the note between left and right: 00 is left, 80 the middle, FF right |

## Commands and keys

Every command can be found by its name with Ctrl+K. A key can be changed on the Settings tab: these are the keys that the program starts with. The note keys (Z to M and Q to I) are not commands and are not listed.

### Everywhere

| Command | Key | What it does |
|---|---|---|
| Play or stop | `Space` | Plays from the start, or stops |
| Metronome | `F8` | Switches the click on every beat on or off |
| Nudge faster (hold) | `Alt+Right` | Plays a little faster while it is held, to line up with other players by ear |
| Nudge slower (hold) | `Alt+Left` | Plays a little slower while it is held, to line up with other players by ear |
| Panic | `Ctrl+Shift+P` | Stops every note that sounds, here and on the MIDI hardware. The song plays on |
| Lock | `Ctrl+Shift+L` | Locks the project for the stage, or unlocks it: the controllers play, and nothing else can be changed |
| Tap tempo | `Ctrl+T` | Tap it on the beat to set the tempo |
| Undo | `Ctrl+Z` | Takes back the last change |
| Redo | `Ctrl+Shift+Z` | Makes the last undone change again |
| New project | `Ctrl+N` | Shows the start screen, where a new project is made |
| Open | `Ctrl+O` | Opens a project file |
| Save | `Ctrl+S` | Saves the project |
| Save as | `Ctrl+Shift+S` | Saves the project under a new name |
| Project history | `Ctrl+Shift+H` | Shows every step of the history and the snapshots, and what they take up |
| Render | `Ctrl+R` | Writes the song to a sound file |
| About noot |  | Says which version of the program this is |
| Import a MIDI file |  | Puts the notes of a MIDI file into the song, with a new module for each of its tracks |
| Export a MIDI file |  | Writes the notes of the song to a MIDI file, as they are heard |
| Render again | `Ctrl+Shift+R` | Renders with the settings of the last time |
| Command search | `Ctrl+K` | Finds anything that can be done, by its name |
| Help area | `F1` | Makes the help area bigger, hides it, or shows it again |
| Full-screen editing | `F11` | Gives the whole window to the editor, or goes back |
| Modules | `F2` | Shows the module editor |
| Pattern | `F3` | Shows the pattern editor |
| Song | `F4` | Shows the song |
| Sample |  | Shows the sample editor: every sample of the project, and the bench |
| Letters |  | Shows the letters: what each letter column of a pattern moves |
| Settings | `F5` | Shows the settings |
| Controllers | `F9` | Shows the controller editor: a desk of your own to play the song from |
| Performance mode | `F12` | Gives the whole window to a view of the controller editor, with large controllers to play, or goes back |
| Browser | `Ctrl+B` | Shows or hides the browser: samples, presets, modules and projects |
| Record | `F10` | In pattern mode: plays the pattern in the editor round and round and writes what is played into the track at the cursor, until record again or stop. In song mode: starts the song at the cursor and records into it, until record again or stop. It keeps the notes you play, the moves of controllers, and the sound of the module that is chosen for that in its menu. With "Knobs to automation tracks" on in the song editor, it also keeps the knobs you turn as automation tracks. With a loop set, the song goes round the loop, and each time round plays what the time before recorded. Shift and a click starts at the start of the loop, or of the song |
| Record from the start | `Shift+F10` | As Record. In song mode the song starts at the start of the loop, or at its own start where no loop is set |
| Capture | `Ctrl+Shift+F10` | Makes a pattern of what you just played on the keys, though nothing was recording. Its length is guessed, in whole bars. In the launcher it goes into a slot and starts |
| Record what is heard | `Ctrl+F10` | Records everything that goes to the sound card into a wav file beside the project, until it is pressed again |
| Play the song | `F6` | Play plays the song from now on |
| Launcher | `Shift+F6` | Shows the launcher in the song editor, where patterns are started by hand, or goes back to the timeline |
| Play patterns | `F7` | Play plays each module's own pattern round and round from now on |
| Octave down | `[` | The note keys play an octave lower |
| Octave up | `]` | The note keys play an octave higher |

### Module editor

| Command | Key | What it does |
|---|---|---|
| Module help | `Shift+F1` | Shows what the selected module is for and what each of its settings does |
| Add module | `Tab` | Lists the modules that can be added, the favourites first. With the list open, shows its next page |
| Delete | `Delete` | Deletes the selected module, link or group |
| Group | `Ctrl+G` | Makes one group of what is selected. Shift and a click selects one more module |
| Ungroup | `Ctrl+Shift+G` | Takes the selected group apart and leaves the modules that were in it |
| Open | `Enter` | Opens the pattern of the selected module. Keeps the selected group open, or lets it shut to one box again |
| Full view | `F` | Shows or hides every setting of the selected module |
| Mute | `Alt+M` | Silences the selected module, group or link |
| Solo | `Alt+S` | Leaves only the selected module or group to be heard |
| Bypass | `Alt+B` | Passes sound through the selected module or group unchanged |
| Freeze |  | Plays a recording of the selected module in its place, or the module again |
| Add module, page before | `Shift+Tab` | Lists the modules that can be added. With the list open, shows the page before |

### Module editor, mixer view

| Command | Key | What it does |
|---|---|---|
| Next strip | `Right` | Selects the strip to the right |
| Previous strip | `Left` | Selects the strip to the left |
| Fader up | `Up` | Turns the selected module up by 1 dB |
| Fader down | `Down` | Turns the selected module down by 1 dB |

### Sample editor

| Command | Key | What it does |
|---|---|---|
| Select all | `Ctrl+A` | Selects all of the sample |
| Copy | `Ctrl+C` | Copies the selected part of the sample |
| Cut | `Ctrl+X` | Copies the selected part of the sample and takes it out |
| Paste | `Ctrl+V` | Puts what was copied where the selection is |
| Play or stop the selection | `Space` | Plays the selected part of the sample, or from the place for a paste on. While it plays, stops it |
| Play or stop the song | `Shift+Space` | Plays the song or the patterns from the start, or stops them |
| Add slice marker | `K` | Puts a slice marker where the selection starts: a beat slicer plays each slice as a note |
| Zoom in | `=` | Shows half as much of the sample, so that it is bigger: around the selection, or around the middle. The + key does the same. The mouse wheel over the wave zooms around the pointer |
| Zoom out | `-` | Shows twice as much of the sample, so that it is smaller |
| Show all | `F` | Shows all of the sample |
| Send to slots |  | Puts a copy of the selection, or of each slice, into the slots of a module: any module that loads a sample, or a new one. The sample that is cut stays as it is |
| Reset the sample |  | Puts the sound of the sample back as it was loaded. Its slice markers and its loop stay |
| Delete | `Delete` | Takes the selected part out of the sample |

### Pattern editor

| Command | Key | What it does |
|---|---|---|
| Listen to the pattern |  | Plays the pattern in the editor on the headphones only, in time with what the audience hears |
| Clear | `.` | Empties the cell, or everything selected |
| Add a track |  | Adds a track to the pattern. In AutoNoot it is one more voice, which sings along at the pitch of its notes |
| Next track | `Tab` | Moves to the next track |
| Track before | `Shift+Tab` | Moves to the track before |
| Copy | `Ctrl+C` | Copies the selected cells |
| Cut | `Ctrl+X` | Copies the selected cells and empties them |
| Paste | `Ctrl+V` | Writes the copied cells at the cursor |
| Paste mix | `Ctrl+M` | Writes the copied cells into the empty cells only |
| Transpose up | `Ctrl+Up` | Moves the selected notes up a semitone |
| Transpose down | `Ctrl+Down` | Moves the selected notes down a semitone |
| Up an octave | `Ctrl+Shift+Up` | Moves the selected notes up an octave |
| Down an octave | `Ctrl+Shift+Down` | Moves the selected notes down an octave |
| Fill between | `Ctrl+I` | Fills the volumes or effect values between the first and last selected rows |
| Stretch | `Ctrl+E` | Makes the selection twice as long, so that it plays at half the speed |
| Squash | `Ctrl+Shift+E` | Makes the selection half as long, so that it plays at twice the speed |
| Humanise | `Ctrl+H` | Changes the volume and timing of the selected notes a little, by chance |
| As heard | `Ctrl+Shift+W` | Shows the notes as they are heard under the chords of the song, or goes back to the notes as written |
| Follow chords |  | Goes to the next way the pattern follows the chords: off, lock, shift, smart |
| Chord helper | `Alt+C` | Shows or hides the chord helper: the notes of the chord and of the key, on the note keys |
| Scale lock | `Alt+L` | With scale lock on, only the notes of the key can be typed into a pattern |
| New variation | `Alt+V` | Makes a variation of the pattern: it follows the pattern and keeps only what is changed in it |
| Clear overwrite | `Ctrl+Backspace` | In a variation, the cell or the selection is as the original has it again |
| Ghost notes | `Alt+G` | Shows or hides the notes a variation has from its original |
| Make unique | `Alt+U` | Makes the variation a pattern of its own, which no longer follows its original |
| Insert row | `Insert` | Puts an empty row into the track at the cursor: what is below moves down |
| Delete row | `Delete` | Takes the row at the cursor out of its track: what is below moves up. Empties what is selected |
| Mute | `Alt+M` | Silences the module of the track at the cursor |
| Solo | `Alt+S` | Leaves only the module of the track at the cursor to be heard, with what its sound goes through |
| Bypass | `Alt+B` | Passes sound through the module of the track at the cursor unchanged |
| List of effects | `Alt+E` | Lists the effects that can go in the effect column at the cursor |
| Remove row | `Backspace` | Takes the row at the cursor out of its track: what is below moves up |
| Select all | `Ctrl+A` | Selects the whole pattern |
| Follow | `Ctrl+F` | Keeps the playing row in view |
| Play from the cursor | `Shift+Space` | Plays from the cursor's row |
| Smaller edit step | `Ctrl+[` | The cursor moves fewer rows after each note |
| Larger edit step | `Ctrl+]` | The cursor moves more rows after each note |
| Up | `Up` |  |
| Down | `Down` |  |
| Left | `Left` |  |
| Right | `Right` |  |
| Up a page | `PageUp` |  |
| Down a page | `PageDown` |  |
| First row | `Home` |  |
| Last row | `End` |  |
| Select up | `Shift+Up` |  |
| Select down | `Shift+Down` |  |
| Select left | `Shift+Left` |  |
| Select right | `Shift+Right` |  |
| Select up a page | `Shift+PageUp` |  |
| Select down a page | `Shift+PageDown` |  |
| Select to the first row | `Shift+Home` |  |
| Select to the last row | `Shift+End` |  |

### Pattern editor, with the cursor on a note

| Command | Key | What it does |
|---|---|---|
| Note off | `1` | Lets the note in this track go |
| Note cut | `Shift+1` | Stops the note in this track at once |
| Pin note | `P` | Pins the note under the cursor, so that the chords never change it, or lets it go |
| Fill (hold) | `F` | While it is held, the cells with the condition FIL play |

### Song editor

| Command | Key | What it does |
|---|---|---|
| Play from the cursor | `Shift+Space` | Plays the song from the cursor |
| Back | `Left` | Moves the cursor back a bar or a beat |
| On | `Right` | Moves the cursor on a bar or a beat |
| To the start | `Home` | Moves the cursor to the start |
| To the end | `End` | Moves the cursor to the end of the song |
| Next marker | `Ctrl+Right` | Moves the cursor to the next marker |
| Marker before | `Ctrl+Left` | Moves the cursor to the marker before |
| Delete | `Delete` | Deletes the selected block, marker or change |
| Duplicate | `Ctrl+D` | Puts a linked copy of the selected block straight after it |
| Make unique | `Ctrl+U` | Gives the selected block a pattern of its own |
| Loop | `Ctrl+L` | Loops the selected block or section, or takes the loop off |
| Add marker | `Ctrl+M` | Puts a marker at the cursor |
| Set the key of the song |  | Opens the key picker for the key the song starts in |
| Add key change | `Ctrl+Shift+K` | Opens the key picker for a change of key at the cursor |
| Add chord |  | Puts the home chord of the key on the chord track at the cursor, for a bar |
| Chord editor | `C` | Opens the chord progression editor under the song, or shuts it |
| Play progression |  | Plays the chord progression in the chord editor on the built-in sound, or stops it |
| Save progression |  | Keeps the chord progression in the chord editor with the project, under its name |
| Put progression in the song |  | Puts the chord progression in the chord editor on the chord track from the cursor |
| Next block display |  | Draws the blocks of the song in the next way: name, rhythm, hits, contour, piano roll, activity |

### Song editor, launcher view

| Command | Key | What it does |
|---|---|---|
| Start the slot | `Enter` | Starts the pattern in the chosen slot, on the next bar. An empty slot stops its lane |
| Start the scene | `Shift+Enter` | Starts every pattern in the row of the chosen slot, and stops the lanes that have none there |
| Stop the lane | `S` | Stops what the lane of the chosen slot plays, on the next bar |
| Stop every lane | `Shift+S` | Stops every lane on the next bar. The song clock goes on |
| Add a scene | `Insert` | Adds a scene with the next pattern of each lane that no scene has yet |
| Empty the slot | `Delete` | Takes the pattern out of the chosen slot |
| Up | `Up` | Chooses the slot above |
| Down | `Down` | Chooses the slot below |
| Listen to the slot | `H` | Plays the slot on the headphones only, before it is started for the audience. Again stops it |
| Left | `Left` | Chooses the slot to the left |
| Right | `Right` | Chooses the slot to the right |

### Controller editor

| Command | Key | What it does |
|---|---|---|
| Edit layout | `E` | Goes between laying the controllers out and playing them |
| Record moves | `R` | Turns record on or off: with it on, the moves of controllers are kept in the song while it plays |
| MIDI learn | `L` | Waits for a control of the MIDI hardware to be moved: it moves the selected controller from then on |
| Delete | `Delete` | Deletes the selected controller |

