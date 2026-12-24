# EDM Bass: wobbles, drops and the donk

Asked for on 2026-12-24: "can you do some research on creating an EDM bass module - for creating earth-shattering bass drops, dubstep wobbles and the signature "bounce" bass of EDM styles like hardstyle, hardbass and UK bounce (in particular, it should have a 'donk' preset). If you are happy with your research, proceed otherwise raise an alert and I can answer any questions. Just call the module "EDM Bass" for now - we may need to rename some modules for consistency later."

This file is the research, the plan and the list of settings. The module is built: `crates/noot-modules/src/edm_bass/v1/mod.rs`.

Two research helpers read the sources. The figures here are as they reported them. Where a figure comes from a forum, from a blog with no author, or from one source only, the text says so.

## 1. What the sounds are

### The wobble

A wobble bass is a low-pass filter whose cutoff is moved by a slow wave that keeps time with the song [34].

- The patch of Sound on Sound [15]: one oscillator bends the pitch of a second (FM), a filter of 24 dB an octave, the slow wave on the cutoff "at maximum depth" with one turn for each eighth note, a sine at the pitch of the note mixed in, a soft distortion after it. One note at a time. A band-pass with "a small amount of resonance" is the variation.
- Other patches use one square [17], or saws [19]. The slow wave is a sine, a triangle [16] or a "saw up" [17].
- The slow wave starts again with each note [17][39].
- The rates that the sources name, as turns for each note value: a quarter note, a quarter triplet [18], an eighth [15][20], an eighth triplet [16], a sixteenth. A producer changes the rate from note to note [19][20]. No source names a rate of a thirty-second note.
- One blog gives the sweep in Hz: from about 250 Hz to 2.4 kHz, under a saw at 110 Hz and a sine sub at 55 Hz that does not go through the filter [19].
- The sub is a sine at 40 to 80 Hz [20][31].
- The tempo of dubstep is 132 to 142 beats a minute, most often 140 [34].

### The growl and the talking bass

- A growl is an FM tone whose FM amount is moved by a slow wave, together with the cutoff. The filter is a band-pass with some resonance, which "mimics a formant filter". A hard distortion comes after it, and a clean sine sub goes beside it [21].
- A talking bass has a filter that is a mouth: a vowel filter [32]. No source gives vowels that are made for a bass synth. The table of Csound for a bass singer [22] gives the first three tones of each vowel: a 600, 1040 and 2250 Hz. e 400, 1620 and 2400 Hz. i 250, 1750 and 2600 Hz. o 400, 750 and 2400 Hz. u 350, 600 and 2400 Hz.
- No source gives FM ratios or amounts for a growl.

### The bass drop

- A sub drop is a sine whose pitch falls, with the volume fading as it goes too low to hear, and a distortion so that it is heard on small speakers [28]. One patch bends by 24 semitones [29]. A forum gives lengths of 3.5 to 6 seconds [30]. No source gives the pitch in Hz or the curve of the fall.
- The long bass of the TR-808: a sine, a pitch envelope that falls in 44 ms, a level that dies away in 1 second, and a valve saturation that is driven hard [26]. The real drum starts more than an octave high for about 6 ms [27]. Blogs give 1 to 4 semitones in 10 to 50 ms [37].
- Club systems play 40 Hz, some play 30 Hz, and few play lower [31].

### The donk

- The donk is "an offbeat bass sound, best described as the noise a metal drainpipe makes when hit by a stick" [1]. It is also called the bamboo bass.
- It came from the Dutch producers Klubbheads and a Yamaha TX81Z: "We just used a funny bass sound from a Yamaha TX81Z rack keyboard in a remix (can't remember which one) and shortly after we used it in 'Kickin' Hard'" [2]. They name no preset. One article says that they programmed it themselves, and gives no source [3].
- From there it went to UK bounce and scouse house, to Spain, and to Russia as hardbass [1][40].
- A recipe in FM [3]: a sine, bent by a second wave at twice its pitch. Raise the amount until the tone is "hollow". Both die away in about 500 to 600 ms. A low-pass only to darken it. Saturation. One note on every offbeat, at 150 beats a minute.
- The best-known bass of the TX81Z, "Lately Bass", has the same ratios, 0.5 and 1.0, and its bending waves die away much faster than its tone [4][5]. No source says that it is the donk.
- A subtractive recipe from a forum has a short pitch envelope and a filter on the same envelope [38]. Its notes are E flat, F and A flat at 78 to 104 Hz.
- The note ends before the next kick [41]. The tempo is 130 to 150 beats a minute.

### Hardbass

- Hardbass is "basically Russian donk", at 150 to 160 beats a minute [6]. Its donk is "harsher and more metallic than its UK cousin", with "distortion and more digital textures" [1].
- No source gives a recipe for it.

### Hardstyle

- The kick of hardstyle is "a pitch envelope" with an attack, a body and a tail, and the tail is in the key of the song [11]. The kick is played as the bass line, after distortion, equaliser and distortion again [7][10]. The middle, at 500 to 1000 Hz, is lifted before the distortion [42].
- The fall of the pitch: from the C above middle C or higher down to a note at 44 to 65 Hz, over 100 to 200 ms [9]. Or from 200 to 400 Hz over 200 to 400 ms [8]. Both pages have no author, and they do not agree.
- The reverse bass is a distorted bass on the offbeat [7]. One page with no author gives it as a saw with a level that comes up over 100 to 150 ms and then falls at once, a low-pass at 200 to 400 Hz and a light distortion [8]. A forum gives a bass on every beat with a slow attack [36].
- The tempo is 150 to 160 beats a minute [7].

### Sounds beside them

- **Organ bass.** UK bounce uses "donk and organ house basslines" [1]. The organ is "Organ 2" of the Korg M1: a low wave, a fifth above it two octaves up, and a square three octaves up, with a filter envelope that falls and has no sustain [12].
- **Warp bass** of bassline and speed garage: a slow wave on the cutoff with one turn for every three sixteenth notes, one note at a time, a glide [13].
- **Garage bass:** a sine bent by a wave an octave up, with an envelope that dies away fast [14]. This is the engine of the donk.
- **Reese:** two saws 30 cents each side of the note, a low-pass at about 650 Hz [23].

### What dedicated bass instruments have

- Sugar Bytes Cyclop: one note at a time, a big "Wobble" knob with rates that follow the tempo, a vowel filter [32].
- FAW SubLab: a clean sine sub that goes round all processing [33].
- Serum and Vital: the distortion can be before or after the filter. The kinds of distortion include a soft clip, a hard clip and a fold [24][25].

### What is not known

- Which preset of the TX81Z the donk was, and its numbers.
- A number for the FM amount, the pitch envelope or the note length of a donk.
- A recipe for the bass of hardbass.
- A reverse bass from a source with an author.
- Vowels for a bass synth.
- The curve and the pitches of a sub drop.

The EDM Bass is therefore set by these figures where there are any, and by choice where there are none. Nobody has listened to it yet.

## 2. The engine

One note at a time. A new note takes the place of the note before. The bass sounds two octaves under its key, so the keys in the middle of the keyboard, and the octave that a pattern starts in, are bass notes. The user asked for this on 2026-12-24, after trying the module: "can you set the EDM Bass module so that C-5 is two octaves below what it is currently?"

1. **Waves.** Two saws and two squares, one of each a little above the note and one a little under it. An FM tone: a sine that a second sine bends. The second sine is at a ratio to the note.
2. **Sub.** A sine at the note, or an octave under it. It does not go through the filter or the drive, so it stays clean.
3. **Pitch.** A note starts a number of semitones from its pitch and comes to it over a time. A short time is the punch of a kick. A long time is a drop. A glide slides from a note that still sounds.
4. **Envelope.** One envelope for the filter and for the FM. It starts at the top and falls to a level.
5. **Filter.** One of three: a low-pass of 24 dB an octave (the ladder filter of the acid synth), a band-pass, or a vowel filter. The vowel filter is three narrow bands. The cutoff picks the vowel: oo at 100 Hz, then oh, ah and eh, and ee at 6400 Hz. Between two vowels the bands are between theirs.
6. **Wobble.** A slow wave that opens the filter from its cutoff, by a number of octaves. One turn takes a number of beats of the song. The wave starts again with each note, so notes on the grid stay in time. The wobble can bend the FM tone as well.
7. **Drive.** A soft clip, a hard clip or a fold, after the filter or before it. It runs at four times the sample rate, which keeps false tones down.
8. **Level.** Attack, decay, sustain and release, after the drive.
9. **Punch.** The hit at the start of a note: the level is higher for the first moment and comes back fast. It is after the drive, so the drive does not flatten it.

Every note starts the same way: each wave starts at the same place. A note that takes the place of a sounding note has waves of its own, and the old note fades out under it in 4 ms. So a pattern of donks is the same donk each time.

The square is the other way up from the saw, so that their overtones add. The same way up, a saw and half as much square leave only a saw an octave higher.

## 3. The settings

| # | Setting | Range | New module | What it does |
|---|---|---|---|---|
| 0 | saw | 0 to 1 | 1 | The level of the two saws |
| 1 | square | 0 to 1 | 0.5 | The level of the two squares |
| 2 | detune | 0 to 50 cents | 8 | How far the two saws and the two squares are from the note. 30 is a Reese |
| 3 | fm tone | 0 to 1 | 0 | The level of the FM tone |
| 4 | fm | 0 to 1 | 0.3 | How far the second sine bends the tone. 1 is 8 radians |
| 5 | fm ratio | 0.5 to 8 x | 2 x | The pitch of the second sine, in times the note |
| 6 | fm env | 0 to 1 | 0 | How much more the tone is bent at the start of a note |
| 7 | sub | 0 to 1 | 0.7 | The level of the sub |
| 8 | sub octave | 0, -1 | 0 | At the note, or an octave under it |
| 9 | bend from | -24 to 48 semitones | 0 | Where a note starts |
| 10 | bend time | 1 to 8000 ms | 60 | How long it takes to come to its pitch |
| 11 | glide | 0 to 2000 ms | 0 | The slide from a note that still sounds |
| 12 | filter | low pass, band pass, vowel | low pass | The type of the filter |
| 13 | cutoff | 20 Hz to 20 kHz | 150 Hz | Where the filter is at rest |
| 14 | resonance | 0 to 1 | 0.3 | How much it rings. In the vowel filter: how clear the vowel is |
| 15 | filter env | -5 to 5 octaves | 0 | How far the envelope moves the cutoff |
| 16 | env decay | 1 to 5000 ms | 200 | How long the envelope takes to fall |
| 17 | env sustain | 0 to 1 | 0 | Where it settles while the key is held |
| 18 | wobble | 0 to 6 octaves | 4 | How far the wobble opens the filter. Up and down in the pad |
| 19 | wobble rate | 4 beats to 1/8 beat | 1/2 beat | How long one turn takes. Across in the pad |
| 20 | wobble shape | sine, triangle, ramp up, ramp down, square | sine | The wave of the wobble |
| 21 | wobble fm | 0 to 1 | 0 | How far the wobble bends the FM tone |
| 22 | drive | 0 to 1 | 0.3 | How hard the sound is pushed. 1 is 40 dB |
| 23 | drive type | soft, hard, fold | soft | The kind of clipping |
| 24 | drive place | after filter, before filter | after filter | Where the drive is |
| 25 | attack | 0.5 to 2000 ms | 2 | The envelope of the level |
| 26 | decay | 1 to 10 000 ms | 500 | |
| 27 | sustain | 0 to 1 | 1 | |
| 28 | release | 1 to 5000 ms | 80 | |
| 29 | volume | -60 to 6 dB | -16 dB | |
| 30 | punch | 0 to 1 | 0 | How much louder the first moment of a note is. At 1 a note starts four times as loud, and is back at its level after 60 ms |

"punch" is the last setting because it was added after the user tried the module: a project that was saved before then keeps its other settings.

**The rates of the wobble**, in beats for one turn: 4, 2, 1, 3/4, 2/3, 1/2, 1/3, 1/4, 1/6, 1/8. A beat is a quarter note. So 1/2 beat is a turn for each eighth note, 1/3 beat for each eighth triplet, and 3/4 beat for every three sixteenth notes. The rate is a switch and not a time that is held in beats: a pattern, an automation track and the pad can then change it from note to note, which a time that is held in beats does not allow.

**The pad.** Across is the rate of the wobble. Up and down is how far it goes. Both are settings, so a pattern column, an automation track, a modulator or the MIDI hardware can move them.

**Parts of the panel:** the pad, and the envelope of the level as a drawing.

## 4. The presets

| Preset | What it is | Where its figures come from |
|---|---|---|
| Wobble | A new module: saws and squares, a low-pass that the wobble opens from 150 Hz to 2.4 kHz, one turn for each half beat, a soft drive | The sweep of [19], the rate of [15][20] |
| FM wobble | An FM tone with its second sine an octave under it, the wobble at its full depth | The patch of [15] |
| Growl | An FM tone that the wobble bends, a band-pass with resonance, a hard drive, a ramp down | [21]. The ratio of 3 and the amounts are a choice |
| Talking | Saws through the vowel filter, a triangle, one turn for each beat | The vowels of [22] |
| Warp | Saws 20 cents apart, one turn for every three quarters of a beat, a glide | [13] |
| Sub drop | A sine and the sub, from two octaves up, three seconds to fall, six seconds to die away | The 24 semitones of [29]. The times are a choice inside [30] |
| 808 | A sine from an octave up for 45 ms, 1.5 seconds to die away, a soft drive pushed hard | [26] |
| Donk | An FM tone with its second sine at twice the note, 450 ms to die away, a soft drive. Its start is a hit: a knock of FM that is over in 70 ms, a pitch that comes down a fifth in 30 ms, and punch | [3]. The amounts, the times of the hit and the pitch are a choice |
| Hardbass | The donk with its second sine at three times the note, bent more, a hard drive, and a pitch that comes down an octave | A choice: [1] says "harsher and more metallic", and no source says how |
| Organ bass | An FM tone with its second sine at seven times the note, which gives the tones six and eight times the note, where the fifth and the high square of the organ are. A filter envelope with no sustain | [12], copied in FM |
| Reverse bass | Saws through a low-pass at 300 Hz after a soft drive. The level comes up over 130 ms and then falls | [8], which has no author |
| Hard kick | A sine from two and a half octaves up, 150 ms to fall, a hard drive before a low-pass at 2.5 kHz | [9] and [8], which do not agree |

Each preset has the volume that makes it about as loud as the others at its loudest.

**The punch of the donk and the hardbass (2026-12-24).** The user tried both: "The Donk and hardbass are close, but need to have a punchier sound". As they were, their level was flat for the first 60 ms, and the knock of the FM took 250 ms to fall. A hit was measured at the F at 87 Hz, as the level of the first 10 ms against the level from 60 to 120 ms:

| Preset | Before | After |
|---|---|---|
| Donk | 1.4 times | 2.9 times |
| Hardbass | 2.0 times | 3.7 times |

What changed in both: the envelope of the FM falls in 60 to 70 ms and bends the tone more, so the knock is sharp. The pitch comes down further and takes 30 ms. The attack is 0.5 ms. The new setting "punch" makes the first moment louder. Their volumes came down, so that the top of the hit is where the tops of the other presets are. The rest of the note is 3 dB quieter than it was. Nobody listened to the result.

## 5. Tests

- A key sounds at its pitch. One note at a time. A glide slides, and only from a note that still sounds.
- Every note starts the same way, also a note that takes the place of a sounding one.
- The saw has every overtone and the square the odd ones. Together they add. Detuned they beat.
- With no FM the tone is a sine. A ratio of 2 gives the odd overtones, 1 the even ones too, 7 the tones 6 and 8 times the note. The envelope bends the tone more at its start.
- The sub is clean with a hard drive at full and the filter shut. It is in step with the driven sound.
- A note with "bend from" starts at that pitch and is at its own pitch after the bend time.
- The wobble opens and shuts the filter once in each turn, for each of the ten rates. At half the tempo a turn takes twice as long. It starts again with each note. Each wave starts where it says.
- The three filters: a low-pass takes the high end, a band-pass takes the note, the vowel filter has the tones of its vowels.
- The drive adds overtones. Soft is round, hard is flat, fold turns back. After the filter is brighter than before it.
- The wobble bends the FM tone.
- The envelope of the level. A cut stops a note with no click.
- With punch all the way up a note starts four times as loud, and is at its level a tenth of a second in. Every note has its hit, also a note that takes the place of a sounding one.
- A key plays the note two octaves under it.
- Every preset sounds, is about as loud as the others, and dies away. The donk is hollow and short and has a knock. The sub drop falls two octaves. The wobble of a new module turns 14 times in three seconds at 140 beats a minute.
- On the screen: the pad sets the rate and the depth, and the rate goes to a whole position.

## 6. Not built

- The four operators, the eight waves and the feedback of the TX81Z. The FM tone is two sines.
- A fall of the pitch in a straight line. The pitch comes to its note fast at first and then slowly.
- A wobble that keeps its place in the song. It starts again with each note.
- The wobble on the volume, and a pump that ducks the bass on each beat. A link from the kick with a compressor does that.
- The compression in three bands that dubstep producers put after a bass ("OTT") [35], a phaser, a notch that moves, a comb filter, wavetables.
- The lift of the middle before the drive that the hardstyle kick has. Resonance with the drive after the filter comes near it.
- More than one note at a time.

## Sources

- [1] https://ra.co/features/3989
- [2] https://tri-poloski.com/KLUBBHEADS
- [3] https://www.bonedo.de/artikel/origins-of-sound-der-donk-bass/
- [4] https://www.soundonsound.com/reviews/yamaha-tx81z-retrozone
- [5] https://raw.githubusercontent.com/soul-lang/SOUL/master/examples/patches/TX/LatelyBass/LatelyBass.soul
- [6] https://www.vice.com/en/article/russias-hard-bass-scene/
- [7] https://en.wikipedia.org/wiki/Hardstyle
- [8] https://beatkey.pages.dev/how-to-make-hardstyle-music
- [9] https://musicproductionwiki.com/articles/how-to-recreate-the-hardstyle-kick
- [10] https://www.native-instruments.com/blogs/blog/hardstyle-music
- [11] https://hardnews.nl/en/workflow-wednesday-with-headhunterz-kicks
- [12] https://www.musicradar.com/tuition/tech/how-to-create-a-korg-m1-style-organ-bass-sound-642650
- [13] https://www.attackmagazine.com/technique/synth-secrets/warping-bass-in-ni-massive/
- [14] https://www.attackmagazine.com/technique/synth-secrets/garage-bass/
- [15] https://www.soundonsound.com/techniques/dubstep-secrets
- [16] https://www.musicradar.com/how-to/lfo-wobble-bass
- [17] https://www.musicradar.com/tuition/tech/how-to-make-filthy-dubstep-wobble-sounds-260013
- [18] https://www.musicradar.com/tuition/tech/how-to-make-a-dubstep-wobble-bass-sound-in-garageband-497980
- [19] https://violetrecording.com/how-to-make-a-wobble-bass/
- [20] https://dubstepforum.com/forum/viewtopic.php?p=900882
- [21] https://www.adsrsounds.com/serum-tutorials/making-a-skrillex-growl-in-serum/
- [22] https://csound.com/docs/manual/MiscFormants.html
- [23] https://www.native-instruments.com/blogs/blog/reese-bass
- [24] https://github.com/mtytel/vital/blob/main/src/synthesis/effects/distortion.h
- [25] https://www.musicradar.com/how-to/a-quick-guide-to-xfer-records-serums-effects
- [26] https://www.musicradar.com/tuition/tech/how-to-create-punchy-hip-hop-808-bass-570807
- [27] https://dafx14.fau.de/papers/dafx14_kurt_james_werner_a_physically_informed,_ci.pdf
- [28] https://www.adsrsounds.com/ni-massive-tutorials/versatile-drop-massive/
- [29] https://www.musicradar.com/tuition/tech/how-to-produce-a-basic-synth-downer-567286
- [30] https://forum.renoise.com/t/making-sub-drops/35849
- [31] https://www.prosoundweb.com/going-deeper-25-hz-is-the-new-50-hz/
- [32] https://sugar-bytes.de/cyclop
- [33] https://www.musicradar.com/reviews/future-audio-workshop-sublab
- [34] https://en.wikipedia.org/wiki/Dubstep
- [35] https://www.musicradar.com/music-tech/plugins/its-loud-in-your-face-and-got-more-punch-than-a-kangaroo-at-boxing-practice-what-is-ott-compression-and-how-do-you-use-it
- [36] https://tranceaddict.com/forums/showthread/t-419781.html
- [37] https://www.audeobox.com/learn/fl-studio/how-to-make-808s-in-fl-studio/
- [38] https://in-thread.sonic-pi.net/t/donk-bass-sound-design-help/9326
- [39] https://docs.native-instruments.com/online-guides/massive-manual/en/the-center-window
- [40] https://www.dazeddigital.com/music/article/61502/1/the-blackout-crew-jax-jones-put-a-donk-on-it-once-more
- [41] https://theproducerschool.com/blogs/featured-blogs/5-essential-bass-patterns-that-define-hard-house-and-trance-music
- [42] https://www.edmprod.com/how-to-make-hardstyle/
