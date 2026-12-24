# Amp feedback - research and design

Date: 2026-12-23. Status: built on the same day as the module "Feedbacker". Sections 1 to 3
are the research and the design as they were before the build. Section 4 says what was built,
where it differs from the design, and what was measured. Nobody listened to it yet.

## 1. What was asked

An effect that models feedback. It does not feed the real sound back. It is made to sound
like the feedback of a guitar amp. The work must:

- look for ways to get the warmer sound of a tube amp,
- look for ways to let the sound tail off pleasantly,
- look for ways to limit the feedback,
- let a controller "ride" the feedback: the mix of the input sound and the feedback is
  brought back and forth,
- give a way to EQ the frequencies that are most prominent, with presets to choose from,
- review the prior art, and say how the effect can be built.

## 2. Research

### 2.1 How real feedback works

| # | Finding | From | What the design takes |
|---|---|---|---|
| 1 | The sound of the amp shakes the strings, the pickup hears the strings, and the amp plays that. This is a loop. The loop rings at a frequency where its gain is 1 or more and where the sound comes round in step with itself (a whole number of turns of phase). | Audio feedback, Barkhausen criterion | The module has a loop inside it with a gain that the user sets. Under 1 it only lengthens a note. Over 1 it rings by itself. |
| 2 | The string can only ring at its own overtones. So the feedback tone is the note, its octave, the fifth over that, and so on. Which one wins depends on the guitar, the amp, the speaker, the room and the distance. A step of a few centimetres can change the winner. | Softube patent, MusicRadar, Premier Guitar | The tone that rings is always an overtone of a tone in the input. One setting, the voice, says which overtones are favoured. |
| 3 | The patent of Softube says it is "more or less unpredictable which harmonic will survive". Their manual calls it "survival of the fittest", and notes that low notes tend to ring on an overtone and high notes on the note itself. | Softube patent and manual | The rule "auto": the overtone nearest to the middle of the voice wins. A low note then rings on an overtone and a high note on itself, with no extra rule. |
| 4 | Without a limit, the level of a loop with a gain over 1 grows for ever. In a real amp the tubes saturate. The more they saturate, the less gain is left, and the level settles where the gain that is left is exactly 1. The patent uses arctan for this and says that one curve of this kind in a loop of straight parts makes a stable ring. | Softube patent | The tube stage is in the loop and is the limiter. The level of the feedback tone depends on the gain only, and not on how loud the input is. Probe 1 confirms it. |
| 5 | Other makers favour the range from about 500 Hz to 1200 Hz. One patent picks the overtone nearest to 800 Hz. One product starts on the highest overtone under 1200 Hz, or under 500 Hz. A sustainer for guitars filters around 720 Hz for its overtone mode. | Harman patent, Line 6 notes, forum report on the Sustainiac | The voice of the first preset has its middle at 700 Hz. |

### 2.2 How others imitate it

| # | Who | How it works | Its controls | What the design takes |
|---|---|---|---|---|
| 1 | Sullivan (1990), as Julius O. Smith tells it | For a string that the program itself makes: string, soft clip, amp, then back into the string with a gain and a delay. A gain over 1 at any frequency makes a howl. The delay says which overtones are favoured. The clip is x - x^3/3. | Gain and delay of the feedback | The loop. It cannot be used as it is: here the sound comes from outside, and there is no string to feed. |
| 2 | Softube, Acoustic Feedback (patent filed 2004) | For the sound of a real guitar. The input is added to a loop of three parts: an amp (arctan), a room (a gain and a delay), and a "string" that is a band filter on one overtone of the note. The note is found with a Fourier transform in two steps: a rough one over a long piece, and a fine one over short pieces that follows vibrato. Feedback starts only when the input is loud enough. | Mix from dry to wet. Feedback: how fast it builds. Tolerance: how easily it survives a change of note. A choice of overtone: octave below, the note, fifth, octave, octave and fifth. | The closest relative of this design: a band filter in a loop with a tube curve. Also: the level of the feedback does not follow the level of the input. |
| 3 | DigiTech, FreqOut (patent of Harman, 2017) | Finds the peaks of the spectrum from 80 Hz to 2 kHz. Picks a target: a set overtone (the note, octave, octave and fifth, two octaves and a third, or an octave below), or by a rule (the strongest overtone, the one nearest 800 Hz, the highest under 800 Hz, or by chance). Makes the tone in two ways: with narrow filters on the input, and with sine waves kept in step with the note. A limiter scales the result. The level rises, holds and falls on a set curve. | Gain. Onset: how fast it builds. Type, with seven positions. Dry on or off. A switch that latches or works only while it is held. | The rules for the overtone. The switch that is held. The review says chords are "less predictable than single notes". |
| 4 | Line 6, Feedbacker (2023) | Not published. It chooses a "reference frequency" from the input: the lowest note of a chord, or the loudest. | Gain, with the advice to put it on a switch that is held. Type: fixed intervals, or "high to low", which starts on a high overtone and steps down as the sound dies. Attack. Release: "how quickly each harmonic dies out or transitions to a different one". Levels for start and stop. Dry level, with the advice to put it on a pedal. Trails: the ring dies away after the effect is switched off. | Riding by two controls: the gain on a button, the dry level on a pedal. A tail that goes on after the effect stops. The choice between the lowest and the loudest tone. |
| 5 | Boss DF-2 (1984), as a review tells it | An oscillator that follows the pitch of the last note. | The pedal is held. | What not to do: "you couldn't bend or add natural vibrato to the feedback sound as it all came from the oscillator". |
| 6 | Boss FB-2 (2011) | A filter that follows the note and lifts the sound around it. Boss says it is "not an artificial, oscillator-driven sound". A review found it more natural than the DF-2, but not the real thing. | The pedal is held. Character and tone. | The feedback tone must be made from the input, so that it bends when the input bends. |
| 7 | Sustainers in guitars (Fernandes, Sustainiac) | A real loop: a coil shakes the strings. In step with the string, the note is held. Out of step, the note turns into an overtone "within seconds". | Off, note, overtone, mix | The move from the note to an overtone over a few seconds is part of the sound that players know. |

### 2.3 What makes a tube amp warm

From the review of Pakarinen and Yeh (2009), which was read in full, and from the notes of
Julius O. Smith.

| # | Finding | What the design takes |
|---|---|---|
| 1 | A soft curve rounds the peaks and adds mostly low overtones. A hard clip adds high ones, which sound harsh. Published soft curves: x - x^3/3, and (3x/2)(1 - x^2/3) used three times in a row. | The soft clip that the program has (`SoftClip` in `noot-dsp`). |
| 2 | A curve that is the same for both sides of the wave adds only odd overtones. A curve that leans to one side adds even ones as well. Even overtones are what is called warm. | `SoftClip` has a lean. The overdrive uses it at 0.35. Probe 3: with no lean there are no even overtones. With a lean of 0.2 to 0.35 the octave of the tone is 20 to 24 dB under the tone. |
| 3 | A tube stage has memory. A loud sound charges the capacitors around the tube and moves its working point for a while. So the curve leans more or less as the level changes. One patent models this as an offset that follows the envelope of the signal. | The lean follows a slow envelope of the level in the loop (about 100 ms). A tone then changes colour as it builds and as it dies. |
| 4 | Sag. The power stage draws more current when it is loud, the supply voltage drops, and the amp is compressed. It recovers as the note dies. | A slow gain that goes down by up to 6 dB as the level in the loop goes up (down in about 20 ms, back in about 200 ms). It evens the level and lets the tone bloom again as it dies. |
| 5 | The parts before and after the curve shape the tone as much as the curve does: a low-pass before it, a high-pass between stages, and the speaker after it. Guitar speakers are listed from about 75 Hz to 5 kHz, with a resonance near 90 to 100 Hz. Smith notes that commercial devices use an equaliser of a few bands before and one after the curve. | After the curve: a low cut at 80 Hz, a small lift at 100 Hz, and a high cut that the setting "warmth" moves from 7 kHz down to 3 kHz. This is the largest part of "warm". |
| 6 | A curve makes overtones above the top of the sample rate, and they fold back as false tones. The makers run the curve at up to eight times the sample rate. A newer way works from the area under the curve (anti-derivative anti-aliasing, Parker, Zavalishin and Le Bivic, 2016). | `SoftClip` already works from the area under its curve. What goes into it here is close to a pure tone, so it needs no higher rate. The module is then not late at all. |

### 2.4 How players ride feedback

- With a real amp: by the distance and the angle to the speaker, and with the volume knob of
  the guitar. The note is played, it starts to die, and the feedback takes over. The player
  then moves to change the overtone, or damps the strings to stop it.
- With the products of section 2.2: a button that is held (FreqOut, FB-2, and the advice of
  Line 6), a pedal on the dry level (Line 6), and a knob for the mix (Softube).
- So there are three things to ride: how much of the sound is feedback (the mix), how hard
  the loop is driven (the gain), and which overtone rings.

### 2.5 Limits of this research

- Sullivan's own paper was not read. What is said of it is from the book of Julius O. Smith.
- The two patents give no numbers: no delay, no width of a filter, no time.
- The notes of Line 6 were read from a copy that users keep. Line 6 does not say how the
  effect works.
- The page on the Boss DF-2 was not found. What is said of it is from a review of another
  product.
- No product was tried or listened to.
- The numbers in section 3 are from probes in Python. They show that the method works. They
  do not show that it sounds good. That needs ears.

## 3. Design

### 3.1 Three ways to do it

| | A - Resonators in a loop | B - A delay line as the string | C - An oscillator that follows |
|---|---|---|---|
| How | A few band filters, each tuned to an overtone of a tone that was found in the input. The input excites them. They sit in a loop with the tube stage. | A delay line as long as one period of the note, in a loop with the tube stage, as in Sullivan's model. It rings at every overtone at once, and a filter in the loop decides which one wins. | Sine waves at the overtones, with an envelope. |
| Like | Softube, and the filter path of DigiTech | Sullivan | Boss DF-2, and the tone path of DigiTech |
| The tone is made from | the input itself, so it bends when the input bends | the loop alone, once it rings | nothing of the input |
| Chords | One resonator for each tone, up to three | Not possible: one length is one note | Possible |
| What can go wrong | The tuning is a little late (see probe 3) | A note that is found a little wrong rings out of tune on every overtone | It sounds stuck on: the complaint about the DF-2 |
| Cost | Low | Low | Lowest |

**Recommended: A.** It is the only one that takes any sound, keeps the feedback in tune with
the input, and grows and dies as a real loop does.

### 3.2 The path of the sound

```
in --+---------------------------------------------- dry ---+
     |                                                      +-- ride --> out
     +--> listen: the strongest tones --> choose: which     |
     |                                    overtone of each  |
     |                                         | tunes      |
     +--> seed --> (+) --> resonators (1 to 3) --> tube --> voice --> wet
                    ^                                         |
                    +---------------- gain <------------------+
```

1. **Listen.** The two sides of the input are added. The strongest tones between 60 Hz and
   2 kHz are found with the Fourier transform that the envelope follower already uses
   (`Strongest` in `noot-dsp`: 4096 frames, a new look every 1024 frames, each peak placed
   between two parts of the spectrum). It gives one tone today. Here it must give up to three.
2. **Choose.** Each tone rings on one of its overtones. The setting "overtone" is "auto" or a
   fixed choice: the note, octave, octave and fifth, two octaves, two octaves and a third.
   With "auto" it is the overtone nearest to the middle of the voice. A note of 110 Hz with
   the voice at 700 Hz rings at 660 Hz. A note of 660 Hz rings on itself.
3. **Seed.** A little of the input goes into the loop, so that the ring starts from the
   input and stays in step with it. The seed is brought to one level, about 20 dB under the
   level where the tube stage starts to round. A quiet note and a loud note then build the
   same way. Under a set level (the setting "wakes at") nothing goes in.
4. **Resonators.** Each is a band filter (`Filter` in `noot-dsp`) about 25 Hz wide, tuned to
   its overtone. It takes the seed and what comes round the loop.
5. **Tube.** The sum of the resonators goes through one tube stage: the soft clip with its
   lean, the lean that moves with the level, and the sag (section 2.3). One stage for all
   the tones is what a real amp is. The tones then fight for the gain that is left, and the
   strongest wins.
6. **Voice.** After the tube stage, the EQ of the loop: a low cut, a high cut, and one wide
   lift with a middle and a width. It says where the loop has the most gain, and so which
   overtones ring first and loudest. This is the EQ for the frequencies that are most
   prominent. A preset of the module is mostly a voice.
7. **Gain.** What comes out of the voice goes back into the resonators, times the gain. The
   setting "feedback" is the gain: 50 % is a gain of 1, the edge. Under it, a note is only
   held longer. Over it, the loop rings by itself.
8. **Ride.** The output is a fade between the dry input and the wet sound. The dry input is
   not changed and is not late. At 0 % the output is the input, frame for frame.

**Build-up and tail.** Both are what the loop does by itself. With a gain over 1 the level
grows by a fixed number of dB each second until the tube stage stops it. With a gain under
1 it falls by a fixed number of dB each second. So the two times are settings, and the
module works the gain out from them:

- "onset": how long the gain takes to glide up to the setting "feedback", when a tone is found.
- "tail": how long the ring takes to fall by 60 dB when the input has gone silent. The gain
  is set a little under 1 for that. At the top of its range the tail is "for ever": the gain
  stays at 1 and the tone is held until the user takes it away.
- A high cut in the loop comes down as the ring dies, as the damping of a string does. The
  high overtones go first, and the tail gets rounder as it gets quieter.

**Limit.** The tube stage is the limit. Nothing that it gives is above 1, so the wet sound is
never louder than the setting "level", for any input and any gain. The sag evens what is
left. No limiter after the mix is needed.

**Riding.** Three controls, all of them settings that can be automated and learned by a
hardware controller:

- "ride" (0 to 100 %): from the input alone to the feedback alone, with the loudness kept.
- "feedback" (0 to 100 %): the gain of the loop.
- "swell", a button that is held: while it is down, the gain is over 1 whatever "feedback"
  says, and the ring does not start its tail. Let go, the tail starts. It does not change
  the settings, as "Cut/fx" of the effects loop does not.

A pad has "ride" from left to right and "feedback" from bottom to top, with a knob for each,
as the pad of the effects loop has. A wheel or a pedal on "ride" brings the feedback in
under a held note. The voice has a setting "move" that slides its middle up and down: it
changes which overtone wins, as a step towards the amp does.

### 3.3 What three probes showed

One resonator at 800 Hz, 20 Hz wide (40 Hz in some runs), a tanh curve, at 48 kHz.

| What was asked | Result |
|---|---|
| Does the level depend on the input? | No. With a gain of 1.05, 1.1, 1.3 and 2.0 the tone settles at -11, -8, -4 and -1.6 dB (RMS, full level is 0). It is the same for an input at -40, -20 and 0 dB. |
| How fast does it build from a seed that is 40 dB down? | 0.64 s, 0.39 s, 0.19 s and 0.08 s at those four gains. |
| How does it die with a gain of 0.9? | 20 dB down in 0.25 s and 60 dB down in 1.0 s. The formula says 1.1 s: 6.9 / (pi x width x (1 - gain)). |
| Does the ring stay in tune with the note when the resonator is tuned a little wrong? | With a seed 20 dB under the tone: yes, exactly on the note, when the tuning is up to 3 Hz off (6 cents at 800 Hz). With a seed 10 dB under: up to 8 Hz off. With a seed 40 dB under: no. The ring is then 1 to 2 Hz off the note and beats slowly with it. |
| Does the loop ring where it is tuned? | Not quite. One frame of delay in the loop pulls it 1 to 2 Hz flat at 800 Hz. The tuning must make up for that. |
| Does it follow vibrato? | With a vibrato of 15 cents and a tuning that is 20 ms late, the ring follows nearly all of it (6.2 to 6.8 of 7 Hz) and is 3 Hz off the note on average. With a tuning that is 80 ms late it follows about half and is 5 Hz off. |
| What does the lean add? | With no lean, only odd overtones: the third one at -26 dB with a gain of 1.1, and at -13 dB with a gain of 3. With a lean of 0.2 to 0.35 the octave comes in at -24 to -20 dB. So "warmth" adds the octave, and "feedback" adds edge. |

What follows from them:

- The limit and the two times work as the design says.
- **The risk is the tuning.** The look that the program has is about 40 ms late. That is
  fine for a held note and too late for a wide vibrato: the ring trails the note and
  sounds like a chorus. The design needs a second, fast look for the fine tuning, as the
  patent of Softube has: the time between the zero crossings of the input, after a wide
  band filter around the overtone. This is the first thing to build and to measure.
- A strong seed locks the ring to the note and leaves little to build. A weak seed gives a
  long bloom and no lock. The glide of the gain gives the bloom, so the seed can be strong.

### 3.4 The settings

Since the review of 2026-12-24 (`MODULE_REVIEW.md`) the setting "level" is "volume", as in every other module.

| Setting | Range | Starts at | What it does |
|---|---|---|---|
| ride | 0 to 100 % | 50 % | From the input alone to the feedback alone |
| feedback | 0 to 100 % | 60 % | The gain of the loop. 50 % is the edge |
| swell | button that is held | | Gain over the edge while it is down. The tail starts when it is let go |
| onset | 20 ms to 8 s, or in beats | 600 ms | How long the feedback takes to build |
| tail | 100 ms to 30 s, or in beats. At the top: for ever | 3 s | How long the ring takes to die when the input has stopped |
| overtone | auto, note, octave, octave and fifth, two octaves, two octaves and a third | auto | Which overtone of a tone rings |
| voice | 150 Hz to 4 kHz | 700 Hz | The middle of the EQ of the loop |
| width | 0.5 to 4 octaves | 2 octaves | How wide that EQ is. Narrow: one overtone wins every time. Wide: more of them ring |
| move | -100 to 100 % | 0 | Slides the voice down or up by up to an octave, for a controller |
| tones | 1 to 3 | 1 | How many tones of the input ring at once |
| warmth | 0 to 100 % | 50 % | The lean of the curve, the sag, and how low the high cut is |
| level | -24 to 0 dB | -6 dB | How loud the feedback tone is at the most |
| wakes at | -60 to -12 dB | -40 dB | The input must be louder than this for a new tone to start |

The panel is made of parts that the program has: the pad and the button that is held (as in
the effects loop), a meter for the level of the feedback tone, knobs for the rest, and the
list of presets. No new part of a panel is needed, and no change to the module interface or
to the save format.

Not in the first build: a display of the overtone that rings (it needs a new part), a
feedback tone with width (it is mono, in the middle), and the tube stage on the dry sound.

### 3.5 Voices: the presets

Each is a starting point. The numbers must be set by ear.

| Preset | voice | overtone | onset | tail | warmth | For |
|---|---|---|---|---|---|---|
| Warm stack | 700 Hz, 2 octaves | auto | 600 ms | 3 s | 60 % | The usual one: a lead that blooms into its octave or fifth |
| Singing | 500 Hz, 3 octaves | note | 1 s | 5 s | 70 % | A note that is held for as long as it is wanted, as with a sustainer |
| Octave bloom | 900 Hz, 1 octave | octave | 800 ms | 2.5 s | 50 % | The note turns into its octave |
| Scream | 1.5 kHz, 1 octave | octave and fifth | 250 ms | 1.5 s | 25 % | Fast and bright |
| Squeal | 2.5 kHz, 1 octave | two octaves and a third | 150 ms | 800 ms | 10 % | The high whistle at the end of a phrase |
| Hollow body | 220 Hz, 1 octave | note | 1.5 s | 6 s | 80 % | The low howl of a guitar with a hollow body. For bass lines and drones |
| Edge of feedback | 700 Hz, 3 octaves | auto | 300 ms | 1.5 s | 60 % | "feedback" at 45 %: no ring by itself, only longer notes that swell |

### 3.6 In a pattern, and with other modules

- Every setting can have a column in a pattern, an automation track, a modulator or a
  hardware controller, as with every module. "swell" is a switch, so a pattern can press it.
- It goes after the sound source and before a delay or a reverb. A distortion before it
  gives it more overtones to choose from. A distortion after it makes the amp of section 2.3
  harder.
- In the send and return of an effects loop it gives two ways to ride it: its own pad, and
  the pad of the loop.

### 3.7 How it will be checked

By numbers, in automated tests with made sounds:

- A pure tone in gives a feedback tone on the right overtone, within a cent or two.
- The level of the feedback tone is the same for a quiet and a loud input, and never above
  "level".
- The onset and the tail take the times that are set, within a fifth.
- With "ride" at 0 %, the output is the input, frame for frame.
- With vibrato in, the feedback tone stays within a few cents of the note. This is the test
  for the risk of section 3.3.
- Three tones in give three tones out with "tones" at 3.
- Silence in gives silence out once the tail is over.
- The sound code does not allocate, and a render gives the same file twice.

Then by ear, by the user. Whether it sounds like an amp, whether the tail is pleasant and
whether the presets are right cannot be measured.

### 3.8 The order of the work

1. The listening part: several tones, and the fast look for the fine tuning. Tested with
   vibrato before anything else is built on it.
2. The loop: resonators, tube stage, voice, gain, the two times. Tested as in section 3.7.
3. The module, its settings, its panel and its presets.
4. The manual, the reference and a picture.
5. A build to listen to. Then the numbers of the presets by ear.

### 3.9 Questions for the user

1. **The name.** "Amp feedback", under "Drive"? "Feedback" alone is already the name of a
   knob on the delay and the flanger.
2. **What it is for.** Mostly one line at a time (a lead, a voice, a bass), or also chords
   and drums? For one line, "tones" can go, and the first build is smaller.
3. **Notes.** A tracker can say which note rings. With a note link into the module, it rings
   on the notes it is given and does not listen. Is that wanted, now or later?
4. **The dry sound.** Does it stay clean, as designed here, or does it go through the tube
   stage too, with a "drive" knob?
5. **For ever.** Is a tone that goes on after the input has stopped, until it is taken
   away, wanted? The design has it at the top of "tail" and on the button.

## 4. What was built (2026-12-23)

The user answered the five questions of section 3.9: the name is "Feedbacker". The input
is likely to be a complex sound and not a single line. There is no note input. The input
goes through the tube stage. A setting "damping" stands at half by default, and at zero the
feedback goes on for ever.

The module is `crates/noot-modules/src/feedbacker/v1/mod.rs`, kind "noot.feedbacker", under
"Drive". It is way A of section 3.1. The manual has its settings. This section says where
the build differs from the design above, and what was measured.

### 4.1 Where it differs from the design

| The design said | What was built | Why |
|---|---|---|
| One tube stage in the loop for all the tones: "the tones then fight for the gain that is left" | Each tone has a soft clip of its own in its loop | With one stage for all, the strongest tone held the others 40 dB down. A chord then never gave a chord, and the user said that the input is a complex sound. |
| The voice is an EQ in the loop | The voice is a share of the gain for each tone: all of it at the middle of the voice, half of it half the width away | A filter in the loop turns the sound, and the loop then rings beside its tone. A gain does not. |
| "tail": a time from 100 ms to 30 s, with "for ever" at the top | "damping": 0 to 100 %. 100 % is 0.3 s, 50 % is 3 s, just over 0 % is 30 s, and 0 % is for ever | The answer to question 5 |
| The tail by a gain a little under 1 | The curves of the soft clips come down, and the tones with them | With a lower gain the tone fell 12 dB in the first fifth of a second and then died slowly. Now it falls by the same number of dB in each second. |
| A high cut in the loop that comes down as the ring dies | Not built | A tone is close to a sine, so there is little top to take off |
| A fast look by zero crossings for the fine tuning | A lock: the angle between the tone in the input and the ring moves the ring | It needs no second way to find a pitch, and it holds the ring exactly on a real overtone of the note |
| The dry sound is not changed and not late | The input and the feedback tone go through the tube stage together, at four times the sample rate. The output is 24 frames late. A setting "drive" (0 to 30 dB) pushes them in | The answer to question 4. Loud sounds of any kind go into this stage, so it needs the higher rate. |
| "move": slides the voice for a controller | Not built | "voice" is a setting that a controller can move |
| Onset and tail also in beats | In time only | Not asked for |
| A low cut at 80 Hz after the curve | A cut at 10 Hz that takes out only what is steady | The input goes through the stage too, and a bass must keep its low notes |
| "level" from -24 to 0 dB, the loudest the feedback tone is | "level" from -36 to 6 dB, after the tube stage, for all that comes out | One stage for both sounds |
| "tones" starts at 1 | It starts at 1 | As designed. The preset "Chord glow" has 2. |

Two more presets were added: "Chord glow" (two tones, a wide voice) and "For ever" (no
damping).

### 4.2 How a tone is kept

- A look takes the eight strongest tones between 60 Hz and 2 kHz. A tone that is more than
  9 dB under the strongest is left out. Two tones that ring within a semitone of each other
  ring once.
- A tone gets a ring when a look hears it and a place is free. The onset then starts.
- A ring keeps its tone for as long as the looks hear it, and for two looks more. Then it is
  let go and dies away, and its place is free. There are six rings for up to three tones, so
  an old tone dies away while a new one comes.
- A look that hears nothing changes nothing. So when the input stops, what rings is left to
  ring, and "damping" says for how long.
- `Strongest` places a peak by the rule that is exact for its window (the loudest part of
  the spectrum and the louder of its two neighbours). A steady tone is placed to under a
  tenth of a Hz. The rule before it was up to 1.5 hundredths of a semitone off, which made a
  ring beat with the overtone it stood beside.

### 4.3 What was measured

With made sounds, in the automated tests and in probes. Nobody listened.

| What | Result |
|---|---|
| Level of the feedback tone for an input at 0.02 and at 0.5 of full level | The same, to within 1 % |
| "feedback" at 52 % and at 90 % | The tone holds at 50 % and at 100 % of its full level |
| A steady note of 220 Hz with overtones, voice at 700 Hz | The tone rings at 660.00 Hz: within a hundredth of a Hz of three times the note |
| The tone left to ring alone, with no damping, for 30 seconds | As loud as before, and within 2 hundredths of a semitone |
| Vibrato of 15 hundredths of a semitone, 6 times a second | The tone is 2 to 4 hundredths off the note on average. Before the lock it was 17. |
| Vibrato of 40 hundredths, 5 times a second | 4 to 7 hundredths off. Before the lock it was 42. |
| A bend of a semitone each way in a second | 1 hundredth off |
| A pure tone with a slow bend | Up to 12 hundredths off: with no overtone to lock to, only the looks move the ring |
| A chord of three notes, "tones" at 1, 2 and 3 | 1, 2 and 3 tones ring |
| Onset of 200 ms and of 2 s | The tone is there after 0.2 to 0.45 s and after 1.4 to 2.2 s |
| Damping of 25 %, 50 % and 100 % | Gone (60 dB down) in 9.5 s, 3 s and 0.4 s, by 10 dB each half second at 50 % |
| A short noise. Silence | No tone. Exactly nothing comes out. |
| A long hiss | It can start a tone near the voice |
| The loudest output for a clipped chord and a clipped hiss, "level" at 0 dB | 1.3 and 1.5 of full level: the filter of the higher rate goes over a little |
| Cost in a release build, one core | 20 seconds of sound in 0.9 to 1.0 seconds, which is about 5 %. Silence: a third of that. |

### 4.4 What is still open

- Nobody listened to it. Whether it sounds like an amp, whether the tail is pleasant and
  whether the presets are right are for the ear.
- With "tones" at 1, the note of a chord that rings is the one that was caught first.
- The feedback tone is mono, in the middle.
- A display of the overtone that rings needs a new part of a panel.

## 5. Sources

- Julius O. Smith, Physical Audio Signal Processing: [Amplifier Feedback](https://ccrma.stanford.edu/~jos/pasp/Amplifier_Feedback.html), [Soft Clipping](https://ccrma.stanford.edu/~jos/pasp/Soft_Clipping.html). They give Sullivan's model: C. R. Sullivan, "Extending the Karplus-Strong Algorithm to Synthesize Electric Guitar Timbres with Distortion and Feedback", Computer Music Journal, 1990 (not read itself).
- Softube: patent [US7572972, System and method for simulation of acoustic feedback](https://patents.google.com/patent/US7572972), and the [manual of Acoustic Feedback](https://cdn.softube.com/user-manuals/acoustic-feedback).
- Sound On Sound: [review of Acoustic Feedback](https://www.soundonsound.com/node/4910104) (2008), [review of the DigiTech FreqOut](https://www.soundonsound.com/reviews/digitech-freqout) (2017).
- Harman: patent [US10056061, Guitar feedback emulation](https://patents.google.com/patent/US10056061).
- Line 6: the notes of Helix 3.70, in [a copy kept by users](https://helixhelp.netlify.app/release-notes/helix/3-70).
- Boss: [the page of the FB-2](https://www.boss.info/us/products/fb-2/).
- Sustainers: [Fernandes](https://fernandesguitars.com/sustainers/), [a sustainer built at home](https://diy-fever.com/misc/diy-sustainer/).
- J. Pakarinen and D. T. Yeh, "A Review of Digital Techniques for Modeling Vacuum-Tube Guitar Amplifiers", Computer Music Journal 33(2), 2009: [a copy](https://www.effectrode.com/wp-content/uploads/2018/08/a_review_of_digital_techniques_for_modeling_guitar_amplifiers.pdf).
- Anti-derivative anti-aliasing: [notes of Jatin Chowdhury](https://ccrma.stanford.edu/~jatin/Notebooks/adaa.html), which give Parker, Zavalishin and Le Bivic (DAFx 2016).
- Physics: [Audio feedback](https://wikipedia.com/wiki/Larsen_effect), [Barkhausen stability criterion](https://www.wikipedia.org/wiki/Barkhausen_stability_criterion), [Guitar speaker](https://www.wikipedia.org/wiki/Guitar_speaker).
- Players: [MusicRadar on amp feedback](https://www.musicradar.com/how-to/how-to-simulate-screaming-guitar-amp-feedback), [Premier Guitar on overtones](https://www.premierguitar.com/state-of-the-stomp-harmonic-convergence-pt-1).
