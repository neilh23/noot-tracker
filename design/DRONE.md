# Drone - research and design

Date: 2026-12-22. Status: built, as package S6.51 of the plan. The user chose A, the map, with
the two displays of C, on 2026-12-22. The module is named "Drone". Section 3.9 says what was
built and where it differs from the design above it. Nobody has listened to it yet.

The mockups are F01 to F03 in [mockups/index.html](mockups/index.html).

## 1. What was asked

A drone machine. It makes a deep sound that changes slowly and does not repeat, of the kind
that dark ambient music and horror films use. The work must:

- look at ways to model frequency modulation and amplitude modulation,
- find a control that is more than a row of LFOs with a knob for each thing: a control by
  dimensions,
- keep changes slow on purpose, and measure them in beats,
- let the rate of an LFO be a part of one Hz.

## 2. Research

### 2.1 What makes a drone move

| # | Finding | From | What the design takes |
|---|---|---|---|
| 1 | Two tones that are a little apart are heard as one tone that swells. The rate of the swell is the difference in Hz: 90 Hz and 90.9 Hz swell 0.9 times a second. If the tones have overtones, overtone number n swells n times as fast. The low part swells and the high part shimmers. | [SuperCollider drone recipes](https://bzoennchen.github.io/supercollider-book/chapters/sounddesign/cookbook/drones.html) | Each tone of the drone is a pair. The gap of the pair is a setting in Hz. |
| 2 | Eliane Radigue uses this beating in the place of rhythm. Phill Niblock builds whole pieces on the beating of tones that are less than a semitone apart. | [Radigue guide](https://selftitledmag.substack.com/p/eliane-radigue-guide), [Niblock chapter](https://eprints.hud.ac.uk/id/eprint/16271/3/GloverPhillIdentity.pdf), [Beat (acoustics)](https://www.wikipedia.org/wiki/Acoustic_beat) | Beating is the main movement, not an extra. |
| 3 | Seven tones that are nearly the same, with about 0.1 Hz between one and the next, make the overtones come forward one at a time. The ear hears a filter that sweeps. Jean-Claude Risset used it. | [Hartmann 1985](https://web.pa.msu.edu/acoustics/fdg.pdf), [Risset beats](https://www.ee.columbia.edu/~marios/projects/risset_beats/risset_beats.html) | The gaps of the eight pairs are not the same. They are spread round one rate. |
| 4 | The gap must move too. The recipes move the pitch of each of 8 voices with a slow random line, at 0.05 to 0.2 Hz and up to 1 semitone. They move the filter at the same rates and the place between left and right at 0.1 Hz. | SuperCollider drone recipes | Each tone has a slow random line of its own for pitch, for level and for its place between left and right. |
| 5 | Movement is slow and small, and its shape is smooth, so that the layers are still heard as one sound. | [Soundbridge](https://www.soundbridge.io/5-steps-to-a-deep-drone), [MusicRadar](https://musicradar.com/news/ambient-sound-design) | Smooth random lines, not square or saw waves. |
| 6 | Radigue sets the oscillators and then leaves them. She works on the modulators and the filters, with a small change each minute or two. | [Analysis of "Kailasha"](https://researchcatalogue.net/view/979475/979500) | The pitches come from one setting. The hand works on a few slow controls. |
| 7 | The Lyra-8 has eight voices in four pairs. A pair can bend the pitch of the next pair, so that all eight are one closed ring. The output can be fed back to bend all of them. Each voice has a vibrato at a rate of its own. Close to the top of the control, the ring starts to move by itself like an LFO. Low voices are bent more than high ones. The voices are not on a scale. | Lyra-8 manual, read from the maker's PDF | The tones bend each other in a ring. One setting says how much. |
| 8 | The Sloth circuits are slow chaos: a point that goes round two centres and changes between them at times that cannot be known. The three kinds take about 15 to 30 seconds, 1 to 3 minutes and 15 to 40 minutes for one round. It is "unpredictable over time, but more orderly than random". | [Triple Sloth](https://modulargrid.net/e/nonlinearcircuits-triple-sloth--), [Sloth in software](https://github.com/cosinekitty/sloth) | One of the paths of the traveller goes between two places in this way. |
| 9 | Space Drone is 96 voices side by side. Each is noise through a narrow filter, with a slow envelope and a place between left and right. It makes wind, rain and "deep and uncanny space sounds". | [Space Drone notes](https://alijamieson.co.uk/2016/07/21/reaktors-spacedrone/) | An "air" layer: noise through narrow filters that sit on the tones. |
| 10 | For "Sicario", the lowest pipes of a church organ were recorded, 32 foot and 16 foot, to make a rumble. Dark ambient is built on drones, on dissonance and on low rumbles. | [Sicario interview](https://laist.com/shows/the-frame/composer-johann-johannsson-used-a-32-ft-pipe-organ-to-create-suspense-in-sicario), [Dark ambient](https://wikipedia.com/wiki/Dark_ambient) | A sub tone below the note, and a control that goes from dark to light. |
| 11 | A Shepard-Risset glide is a set of sines an octave apart that all slide together. A fixed bell shape sets how loud each is, so the top and the bottom fade. The ear hears a fall or a rise that has no end. "Dunkirk" (2017) uses it. | [Shepard tone](https://en.wikipedia.org/wiki/Shepard_tone), [Risset glides](https://cycling74.com/2013/11/20/risset-glissandos-and-strange-loops-2) | A "slide" setting: one octave down or up in a number of beats, with no end. |

### 2.2 The rate decides what a modulation is

The same modulation is heard as four different things. Only its rate changes.

| Rate | One turn | Heard as |
|---|---|---|
| below 0.05 Hz | more than 20 seconds | A tide. The sound is another sound a minute later, and the ear does not hear it change. |
| 0.05 to 2 Hz | 20 seconds to half a second | A swell. |
| 2 to 15 Hz | | A tremor. It is strongest near 4 Hz. |
| 15 to 300 Hz | | Roughness. It starts at about 15 Hz and is strongest near 70 Hz. |
| above about 300 Hz | | New tones beside the first one. |

From [Zwicker and Fastl](https://rd.springer.com/chapter/10.1007/978-3-540-68888-4_11) and the
[notes on their measures](https://community.sw.siemens.com/articles/en_US/Knowledge/sound-modulation-metrics-fluctuation-strength-and-roughness).
The sources do not agree where roughness ends: 300 Hz or 500 Hz. The first row is not from
them. It is the range that the Sloth circuits and the Ochd module work in.

Two tones are also rough together because of the distance between them. They are roughest when
they are about a quarter of a "critical band" apart, and smooth when they are the same or more
than one band apart
([Plomp and Levelt](https://www.math.miami.edu/~armstrong/592sp15/Plomp_Levelt_1965.pdf),
[critical band](https://www.sfu.ca/sonic-studio-webdav/cmns/Handbook/Critical_Band.html)).
A cluster of tones a quarter tone apart is rough for this reason.

What follows for the design:

- A rate must go from about 0.001 Hz to tens of Hz on one control. Three places after the
  point are shown.
- A rate is drawn on a ruler that has the four ranges on it. The user sees what a rate will be
  heard as before they hear it.

### 2.3 Ways to model amplitude modulation and frequency modulation

| Model | In signal terms | Sound | Cost |
|---|---|---|---|
| A pair that beats | `sin(f) + sin(f + gap)` | A level that swells `gap` times a second. No LFO is needed. The depth is the balance of the two. | 1 more oscillator for each tone |
| Amplitude modulation | `tone * (1 + depth * wave)` | Slow: a swell. Fast: two new tones at `f - rate` and `f + rate`, each half as strong as the depth. | 1 slow wave |
| Frequency modulation, slow | `f * 2^(cents * line / 1200)` | A pitch that drifts. Depth is in cents. | 1 slow random line |
| Frequency modulation, fast | `sin(phase + index * other)` | New tones at `f + k * rate` and `f - k * rate`. A higher index makes more of them. If the two pitches are nearly in a simple ratio, the new tones land close to the overtones and beat with them: a colour that turns slowly. If they are far from a simple ratio, it is a bell or metal. | none: the other tone is there |
| A tone that bends itself | `sin(phase + feedback * last output)` | From a sine to a buzz to noise. | none |
| A ring of tones that bend each other | tone k is bent by tone k + 1, and the last by the first | Growl. Close to the top it moves by itself (Lyra-8). | none |
| A slow random line | smooth noise, read at `time * rate` | Movement that does not repeat. It is the same each time from the same place in the song, because it is read from the time and not added up. | small |
| Many rates from one | 8 rates spread round one rate, not in simple ratios | The 8 lines never line up, so the pattern does not come round. The [Ochd](https://www.gearnews.com/ochd-8-drifting-modulation-lfos-from-divkid-and-instruo) has 8 LFOs with one rate control, from fastest to slowest, "not synced or in ratio". | none |
| Two slow waves as one | their sum or their product, and one can bend the other (the "Hyper LFO" of the Lyra-8) | A long pattern from two rates. | small |
| A point round two centres | slow chaos (Sloth) | Long calm, then a change that cannot be known. | small |
| A level for each band | noise through many narrow filters, each with a slow envelope (Space Drone) | The colour changes while the loudness stays. | 1 filter for each band |

The rows on fast frequency modulation and on a tone that bends itself are textbook knowledge.
They were not looked up in this research.

Frequency modulation and amplitude modulation of one tone can be drawn as one picture. Put the
pitch across and the level up. The tone is a dot. Frequency modulation moves the dot left and
right. Amplitude modulation moves it up and down. With both, the dot goes round a small orbit.
The width of the orbit is the depth of the frequency modulation. Its height is the depth of
the amplitude modulation. The mockups use this picture.

### 2.4 Ways to control many settings with few

| Way | How it works | From |
|---|---|---|
| Few to many | A small number of controls moves a large number of settings by fixed rules. One control for each setting gives fine control and makes sound design hard. | [Gibson and Polfreman, NIME 2020](https://www.nime.org/proceedings/2020/nime2020_paper10.pdf) |
| Presets on a plane | Known sounds are put at places on a plane. A cursor between them makes a blend. Six models are compared: circles that overlap ("nodes"), planets that pull, the distance to the presets inside a radius, beams of lamps, triangles between presets, and "natural neighbour" areas. With the same places, each model makes another sound. | same paper |
| What the plane must show | Where on the plane the sound changes. Which presets are in the blend, and how much of each, as bars. Which settings change between two places: the older displays do not show this. The authors report from their tests that more to see gave wider exploring, faster moves and better aim. | same paper |
| Four sounds at four corners | A stick mixes four oscillators. The place of the stick can be recorded as an envelope of five stages, so the mix moves by itself. | [Prophet VS review](https://www.soundonsound.com/reviews/sequential-prophet-vs-retrozone), [Vector synthesis](https://www.wikiwand.com/en/articles/Vector_synthesis) |
| A dot that keeps going | The Orb of Omnisphere is a round control. It blends between scenes that the program makes by itself. "Inertia" keeps the dot going after the hand lets go. The movement can be recorded. "Depth" sets how strong the effect is. | [Orb manual](https://support.spectrasonics.net/manual/Omnisphere2/orb/index.html) |
| Three coordinates | The Spherical Wavetable Navigator has six channels. Each has an oscillator and an LFO. All move through a block of 3 x 3 x 3 wave shapes by depth, latitude and longitude. It is made for "slowly morphing drones". | [4ms manual](https://analoguehaven.com/4ms/spherical-wavetable-navigator/manual.pdf), [review](https://soundonsound.com/node/4923468) |
| One rate for many | See the Ochd in 2.3. | |

What follows for the design:

1. A small number of directions, each with a meaning that can be heard.
2. A place in those directions, and a traveller that moves from that place by itself. The
   traveller is the answer to "more than a row of LFOs": one slow movement changes many
   settings together, and it has a place, a reach and a path that can be seen.
3. For the eight tones, a setting is a middle value and a spread. It is not eight values.
4. The picture shows where the sound is, where it has been, and what is changing.
5. Every change of a direction takes a time, in beats.

### 2.5 Limits of this research

- I did not get three papers with the full results of the tests on presets on a plane: one
  site was down and two refused. The findings above are from the NIME 2020 paper, which names
  them.
- The times of the Sloth circuits are from shop pages, which do not agree. The software copy
  gives the circuit only as equations with no part values.
- The details of Space Drone are from one short blog post.
- One part of the SuperCollider page (on wave tables) did not load.
- Nothing was listened to. The numbers in section 3 are places to start from. They must be set
  by ear.

## 3. Design

### 3.1 The module

"Drone" (`noot.drone`) is a source under SYNTHS. It has a stereo output and no input.

- A note starts a drone on the pitch of the note. Up to 4 notes sound at once.
- A drone fades in over a number of beats. When the note is let go, it fades out over a number
  of beats.
- The shared slide effect (`G`) moves a drone to a new note over a number of beats.
- All the settings are settings like those of any module. A pattern can draw lines for them, a
  controller can move them and an LFO module can be linked to them.

### 3.2 The engine

One drone is eight tones, a sub tone and air.

```
 note --> root
            |
   +--------+---------------------------------------------+
   |  8 tones, each a pair of sines `gap` Hz apart        |
   |    pitch = root x stack ratio, moved by drift        |
   |    level = tilt x bell x swell                       |
   |    each tone is bent by the next (cross) and by      |
   |    itself (feedback), then folded                    |
   +--------+---------------------------------------------+
            |                    sub: a sine below the root
            |                    air: noise through 8 narrow filters on the tones
            v
       low-pass (colour) --> soft limit --> left and right
```

| Part | What it does | Setting |
|---|---|---|
| Stack | The ratios of the 8 tones to the root. It moves without steps through: one note in octaves, fifths, the overtones 1 to 8, a minor chord, a chord with a tritone and a minor second, a swarm (8 tones inside a minor third), metal (the ratios of a metal bar). Between two of these, each tone slides in a straight line of pitch. | Tension, or Stack |
| Pair | Each tone is two sines. The gap is in Hz, so it is the rate of the beating. The 8 gaps are spread round the setting. | Beat, in Hz |
| Drift | A slow random line for each tone moves its pitch. | depth in cents, rate in Hz |
| Swell | A slow random line for each tone moves its level. The 8 tones together keep about the same loudness, so a swell changes the colour more than the level. | depth, rate in Hz |
| Cross | Tone k is bent by tone k + 1, in a ring. | depth |
| Feedback | Each tone is bent by its own last output. | depth |
| Fold | The wave is folded back when it is driven: more overtones. | drive |
| Tilt and colour | How loud the high tones are, and a low-pass filter over the sum. | Light, or Tilt and Colour |
| Sub | A sine one octave below the root, with a slow swell. | level |
| Air | Noise through 8 narrow filters on the pitches of the tones: wind with a pitch. | level |
| Slide | All the tones go down or up together with no end. A bell shape over the pitch sets how loud each is. A tone that leaves at one end comes back at the other. | one octave in N beats, down or up |
| Width | Each tone has a place between left and right that drifts. | amount |

The engine is small: 16 sines and 8 filters for a note. The woodwind is 80 overtones for a note.

### 3.3 Time: beats and Hz

- Times of change are in beats: Fade in, Fade out, Glide (to a new note), Travel (to a new
  place, see 3.4), Slide (beats for one octave) and Cycle (one turn of the traveller). They go
  up to 256 beats, and Cycle to 1024. The module reads the tempo of the song, so the times
  follow it. The list of lengths that a time "held in beats" can have ends at 16 beats, so
  these settings have "beats" as their unit and do not use that list.
- Rates are in Hz, from 0.001 Hz up, with three places after the point. Under each rate is the
  length of one turn in beats at the tempo of the song: "0.021 Hz - 1 turn in 48 beats".
- The slow random lines are read from the time. A render is what was heard, and the sound is
  the same each time the song is played from the same place.

### 3.4 Three ways to steer it

The engine is the same in all three. They differ in what the user holds.

#### A - The map (mockup F01)

The user holds four directions. Each moves several parts of the engine by fixed rules.

| Direction | At 0 | At 1 | Moves |
|---|---|---|---|
| Tension | one note in octaves | a swarm, then metal | Stack, and how far the 8 gaps are spread |
| Light | the sub and the low tones, filter closed | the high tones, filter open, air | Tilt, Colour, Sub, Air |
| Unrest | nothing moves | each tone drifts 50 cents and swells all the way | depth of Drift and Swell, Width, how far the 8 rates are spread |
| Grit | clean sines | torn | Cross, Feedback, Fold |

Tension and Light are a map: Tension across, Light up. Unrest and Grit are two knobs beside it.
On the map are:

- **Home**: where the user puts the sound.
- **The traveller**: where the sound is now. It moves from home by itself, as far as **Reach**,
  and one turn of its path takes **Cycle** beats. The paths are: Still, Circle, Wander (a slow
  random line) and Between. Between goes between home and a second place, **Far**. It stays near
  one of them for a long time and then crosses, at times that cannot be known.
- **Travel**: when home is moved, by hand or by a line in a pattern, the sound takes this many
  beats to get there.
- The trail of the last 64 beats.

Three rates are set on one ruler: Beat and Motion in Hz, and the Cycle of the traveller in
beats. Motion is the rate of Drift and Swell.

About 20 settings.

#### B - Places and a route (mockup F02)

The user makes up to 6 places. A place is a full set of the 12 sound settings of the engine,
with a name. The places are put on a plane, each with a circle for how far it reaches. A dot
between them blends them by distance. The plane shows where the circles overlap, the share of
each place as a bar, and the settings that differ between the places in the blend.

A route says where the dot goes: "stay at Deep hall for 32 beats, go to Swarm in 64 beats,
stay 16, go to Wind in 128 beats", and round again. The route is drawn on the plane.

About 115 settings: 6 x 12 for the places, 18 for where they are, 24 for the route.

#### C - The field (mockup F03)

The user holds the engine itself, with no rules in between. The 8 tones are dots on a field
with pitch across and level up. Each dot goes round its orbit: the width is its drift and the
height is its swell. Handles on the field set the stack, the tilt and the filter. Three clocks
on the ruler set the rates of Beat, Drift and Swell, each with a spread over the 8 tones.
There is no traveller. Slow change comes from the clocks and from lines in a pattern.

About 24 settings.

#### How they compare

| | A - Map | B - Places | C - Field |
|---|---|---|---|
| What the user learns | 4 directions | to build places first | the engine |
| Time to a first good sound | a drag of one dot | long: at least 2 places | middle |
| Moves by itself over minutes | yes, the traveller | yes, the route | only by its clocks |
| A change at bar 33, written in a pattern | a line for Tension or Light | a route, or an effect "go to place n" | a line for any setting |
| The user can get a sound I did not plan | no: the rules are fixed | yes | yes |
| Settings | about 20 | about 115 | about 24 |
| Fits "settings are numbers in a list" | yes | badly: the list is long, and a place has a name | yes |
| Work | middle | most | least |

#### What I recommend

A, with the two pictures of C as displays: the field of the 8 tones and the ruler of rates.

- It is the control by dimensions that was asked for, and each direction is one line in a
  pattern.
- The traveller takes the place of the row of LFOs. It is one movement that the user can see.
- The pictures of C show what the map does to the engine, so the rules are not hidden.
- B is the most free, and it is the most work for the user before any sound is good. A preset
  of A with its home and far places does most of what two places of B do.

If A is built first, C can be added later as a second tab over the same engine: its settings
are then the values that the map starts from.

### 3.5 In a pattern

- A note in the note column starts a drone. `OFF` lets it go, and it fades out.
- `G` slides to the new note in Glide beats.
- The volume column sets the level of a drone.
- A line drawn for Tension, Light, Unrest or Grit moves the sound. Travel makes a step into a
  slow move, so two numbers 64 rows apart are enough.
- No new effect letters are needed for A and C. B needs one: "go to place n".

### 3.6 How it will be checked

Nobody can hear a build in the automated tests, so the tests measure. Each test is a sentence
that says what the module does:

- a pair with a gap of 0.5 Hz swells once in 2 seconds,
- with Unrest at 0 and the traveller still, the spectrum of second 60 is the spectrum of second 1,
- more Tension puts more pairs of tones inside a quarter of a critical band of each other,
- more Light moves the middle of the spectrum up, and more Grit adds overtones,
- a move of home takes Travel beats, at 60 and at 120 beats a minute,
- a fade in of 8 beats is at full level after 8 beats, and not before,
- the endless slide keeps its loudness and the middle of its spectrum through 3 octaves,
- the traveller stays inside its reach, and Between spends most of its time near home or far,
- no corner of the map clips or goes silent,
- the sound is the same twice from the same place in the song,
- a drone that has faded out takes no more work.

What the tests cannot say: if it sounds good. The numbers of the rules of the map must be set
by ear, by the user.

### 3.7 What the program needs

- Module interface 0.32: two new parts for the panel. One is a map with a home, a far place, a
  reach and a trail. One is a display that the module writes: the field of tones or the ruler.
  The pad that VocalNoot has is close to the map, and it has marks for sounds of speech only.
- Knobs must show three places after the point for a small number of Hz.
- B also needs places with names, which a list of numbers cannot hold.

### 3.8 Questions for the user

The answers of 2026-12-22, in the words of the user: "Lets go for F01 with the displays of
F03. 2. Agree with those names 3. Up to 4 notes - allow up to 2 octaves variance between the
notes 4. Don't need to have specific reverb in the module", and before that "Lets go for - the
Map. Please just call it "Drone"". The questions were:

1. Which way to steer: A, B or C, or A with the displays of C as recommended?
2. Are Tension, Light, Unrest and Grit the right four directions? Is there a fifth, for example
   the endless slide?
3. Up to 4 notes at once: is that enough, or is one drone enough?
4. Is there to be a reverb inside the module? The design has none: the program has a reverb
   module, and a preset of a group "Drone and hall" can be given with it.
5. Is the name "Drone", or a name with "Noot" in it?

### 3.9 As built

The module is `noot.drone` in `crates/noot-modules/src/drone/v1/mod.rs`. It has 19 settings: tension,
light, unrest, grit, far tension, far light, path, reach, cycle, travel, beat, motion, fade in,
fade out, glide, slide, slide direction, width and volume. It has 8 presets.

The rules of the map, as numbers. They are constants at the top of the file, and they are
starting values: nobody has set them by ear.

| Direction | Rule |
|---|---|
| Tension | The stack is one of seven, at equal steps from 0 to 1, and between two of them each tone slides in a straight line of pitch. The sound stays a while near each of the seven. The gaps of the 8 pairs are spread up to two octaves to each side of Beat. |
| Light | A tone is quieter by 12 dB for each octave of pitch at 0, and all tones are equal at 1. The filter is 1 octave over the note at 0 and 7 octaves over it at 1. The low tone is half as loud as the eight tones at 0, and 24 dB under that at 1. The air starts at 0.4 and is 9 dB under a tone at 1. |
| Unrest | At 1 the pitch of a tone drifts 50 cents to each side, its level swells down to nothing, its place between left and right moves by a quarter of the width, and the rates of the 8 tones are spread two octaves to each side of Motion. |
| Grit | At 1 the next tone bends the phase of a tone by 2 radians and the tone bends itself by 0.8. The wave is driven into a sine fold by up to 4.7 radians. |

A new Drone has a cycle of 192 beats, since 2026-12-23. It was 96 beats. The user listened to
the default and found that the pitches changed too fast ("a nauseous feeling"), and asked for
about half the rate. In the default sound the pitch of a tone moves because the sound travels
across the map through the tension: at 120 beats a minute, by 15 cents a second as a mean and
119 at the most over eight minutes. The drift of unrest is 0.4 cents a second. Twice the
beats for a turn is the same path at half the speed: 6 cents a second as a mean, and 51 at the
most. The two presets that do not set their cycle ("Black water" and "Torn") have the new one.

Where the build differs from the design in 3.1 to 3.7:

- The "metal" stack is the overtones of a free bar (1, 2.756, 5.404, 8.933) with the same one
  and two octaves lower. It is not taken from the Bars module, which has no such table.
- The two sines of a pair are worked out as one sine times a slow swell. That is the same
  sound, and half the work.
- Each tone starts a quarter of a swell after the one before. Two tones at one pitch are then
  as loud together as two tones apart, so the loudness does not depend on chance.
- Each band of the air is a band-pass filter. A filter that only rings also lets a floor of low
  noise through, and eight of them add up.
- In the endless slide the 8 tones are put an octave apart from each other, so that one comes
  in at one end as another leaves at the other. The stack is heard over four octaves then.
- With no note sounding, a change of the four directions is there at once. Travel is for a
  drone that sounds.
- A short press of a key gives no sound, because the note fades in over beats. The key is held.
- The clocks of the slow lines, of the traveller and of the slide run on while the song is
  stopped. When the song starts they are set from the place in the song. A song that loops or
  jumps while it plays leaves them: a pattern of 16 beats that loops does not cut a cycle of
  192 beats short each time round.
- A note at the pitch of a note that fades out takes its voice over, and the voice fades in
  again from where it is. A pattern that loops ends its note and starts it again in the same
  moment, and the drone is held through that as if the note went on.
- Each note has its own filter, which follows its pitch. Notes two octaves apart, as the user
  asked, keep the same colour. No limit is put on how far apart notes are.
- The tones display shows the pitch and the level of each tone as it is now, the low tone as a
  square, the filter of each note as a line, and the air as a ring. It does not draw orbits:
  the dots move.
- Three panel parts were added to the module interface (0.32), not two: the map, the tones
  and the ruler of rates.

The checks of 3.6 are tests in `crates/noot-modules/tests/modules.rs`, under "Drone". Two
are not as planned:

- "More tension puts more pairs inside a quarter of a critical band" holds from one note up to
  the swarm (0, 0, 0, 1, 3 and 28 pairs). The metal stack after it has fewer close pairs. It
  is tense because its tones are no overtones of one note. The test says so.
- "Nothing changes" is checked over half a minute, not a minute, to keep the test short.

## 4. Sources

- [SuperCollider drone recipes](https://bzoennchen.github.io/supercollider-book/chapters/sounddesign/cookbook/drones.html)
- [The ultimate guide to ambient sound design, MusicRadar](https://musicradar.com/news/ambient-sound-design)
- [5 steps to a deep drone, Soundbridge](https://www.soundbridge.io/5-steps-to-a-deep-drone)
- [Dark ambient, Wikipedia](https://wikipedia.com/wiki/Dark_ambient)
- [Lyra-8 manual, Soma Laboratory](https://cdn.shopify.com/s/files/1/0527/2557/9960/files/LYRA-8_manual_Eng_V2_1.pdf)
- [Lyra-8 review, Sound On Sound](https://www.soundonsound.com/reviews/soma-laboratory-lyra-8)
- [Reaktor's Space Drone](https://alijamieson.co.uk/2016/07/21/reaktors-spacedrone/)
- [Spherical Wavetable Navigator manual, 4ms](https://analoguehaven.com/4ms/spherical-wavetable-navigator/manual.pdf) and [review](https://soundonsound.com/node/4923468)
- [Triple Sloth, ModularGrid](https://modulargrid.net/e/nonlinearcircuits-triple-sloth--) and [Sloth in software](https://github.com/cosinekitty/sloth)
- [Ochd, Gearnews](https://www.gearnews.com/ochd-8-drifting-modulation-lfos-from-divkid-and-instruo)
- [Hartmann 1985, on Risset's tones](https://web.pa.msu.edu/acoustics/fdg.pdf) and [Risset beats](https://www.ee.columbia.edu/~marios/projects/risset_beats/risset_beats.html)
- [Shepard tone, Wikipedia](https://en.wikipedia.org/wiki/Shepard_tone) and [Risset glissandos, Cycling '74](https://cycling74.com/2013/11/20/risset-glissandos-and-strange-loops-2)
- [Fluctuation strength and roughness, Springer](https://rd.springer.com/chapter/10.1007/978-3-540-68888-4_11) and [Siemens notes](https://community.sw.siemens.com/articles/en_US/Knowledge/sound-modulation-metrics-fluctuation-strength-and-roughness)
- [Plomp and Levelt 1965](https://www.math.miami.edu/~armstrong/592sp15/Plomp_Levelt_1965.pdf) and [Critical band, SFU handbook](https://www.sfu.ca/sonic-studio-webdav/cmns/Handbook/Critical_Band.html)
- [Eliane Radigue's essential drone records](https://selftitledmag.substack.com/p/eliane-radigue-guide), [analysis of "Kailasha"](https://researchcatalogue.net/view/979475/979500), [on Phill Niblock](https://eprints.hud.ac.uk/id/eprint/16271/3/GloverPhillIdentity.pdf), [Beat (acoustics), Wikipedia](https://www.wikipedia.org/wiki/Acoustic_beat)
- [Johann Johannsson on "Sicario", LAist](https://laist.com/shows/the-frame/composer-johann-johannsson-used-a-32-ft-pipe-organ-to-create-suspense-in-sicario)
- [Star Interpolator, Gibson and Polfreman, NIME 2020](https://www.nime.org/proceedings/2020/nime2020_paper10.pdf)
- [Prophet VS, Sound On Sound](https://www.soundonsound.com/reviews/sequential-prophet-vs-retrozone) and [Vector synthesis](https://www.wikiwand.com/en/articles/Vector_synthesis)
- [The Orb, Omnisphere manual](https://support.spectrasonics.net/manual/Omnisphere2/orb/index.html)
