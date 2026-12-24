# Bouncing ball: a note effect

Asked for on 2026-12-24: "can you do some research for a new note effect (similar to the arpeggiator) - "Bouncing Ball", this will repeat the note with a bouncing ball rythm, loosely based on the effect made famous by the Aphex Twin track "Bucephalus Bouncing Ball", it should include a loop mode, whereby after reaching a certain limit, the effect is reversed until an OFF is received."

This file is the research, the plan and the list of settings. The answer of the user after the plan was "Build it in this session".

## 1. Research

### The track

- Richard James has not said how the rhythm of "Bucephalus Bouncing Ball" (1997) was made.
- Sean Booth of Autechre says that their track "Drane" used a delay that speeds up, that the track of James was an answer to it, and that "Drane2" answered that [1].
- Benn Jordan says the track was made with the Composers Desktop Project [2]. A paper that measured one run of the track found 20 hits over two bars, on a grid of 64th notes, and reads that as programmed by hand [3]. These three accounts do not agree.
- Nobody has published the ratio between one gap and the next. A forum post says that each gap at 0.75 of the one before "fits neatly into two measures" [6]. A model of such rolls for breakbeat cutting (BBCut, by Nick Collins) uses "a geometric progression" with a ratio of 0.9 by default, and lets the hits get fast enough to be heard as a pitch [4][5].

### A real ball

- Each time in the air is the one before, times a fixed number: the bounciness of the ball on that floor. Measured from the sound of the hits: a rubber ball on stone 0.95, on wood 0.92 [7]. A table tennis ball on steel 0.89 to 0.92, a basketball 0.76 to 0.78 [9]. A steel ball on concrete 0.60 [10].
- So the gaps are a geometric series, and their sum has an end: an ideal ball makes "an infinite number of bounces in a finite time" [8]. With a first gap of one beat and a ratio of 0.75, all the gaps together are four beats: one bar.
- A real ball stops when its time in the air is about twice the time it touches the floor [8].
- A ball that hits the floor harder is louder, and how hard it hits goes with its time in the air. So the hits get quieter as the gaps get shorter.

### Other tools

- "Bouncing notes" (a note effect for Max for Live) is the nearest: gravity, first throw, rebound, a note length that is a part of the gap, a shortest gap, a switch that goes on at the shortest gap, and a switch that makes the gaps grow [11].
- The MIDI echo of Cubase has a number of repeats and a "delay decay": under 100 % each gap is shorter, "like the sound of a bouncing ball". Only its first gap is in time with the song [12][13].
- The delay of Audacity has the types "bouncing ball" and "reverse bouncing ball", with a level and a pitch change for each echo [14].
- Other tools fit a set number of hits into a set time (Sinevibes Dispersion, Befaco Burst, Bitwig) [15][16][17].
- What a tool does at very short gaps: most have a set number of hits. One has a shortest gap, and then stops or goes on at that gap [11].
- Reverse is always the same curve the other way round, by a switch or a knob that goes both ways. One tool (LDM G-Delay) has "up and down" in one pass [18]. No tool was found that goes back and forth until the note ends. That is what the user asked for.

### What is not known

- How the track was made, and its ratio. 0.75 is a guess of a listener, and 0.9 is the default of a model.
- No figures were found for the track on how loud each hit is, on runs that go backwards, or on its shortest gap.
- The pages [3], [5] and [6] were read as search excerpts only.

## 2. The effect

The Bouncing ball is a note effect, as the arpeggiator is: it makes no sound. It is played notes, and it plays notes to other modules along note links.

1. A key that goes down drops a ball: the note is played at once.
2. The note is played again after the first gap, and then again and again. Each gap is the one before, times the bounce.
3. Each hit is quieter than the one before, by as much as "fade" says. With a fade of 1, a hit is as much quieter as its gap is shorter.
4. A gap that would be shorter than the shortest gap is not played. With "loop" off, the ball then rests: no more notes come until a key goes down. With "loop" on, the ball goes back: each gap is longer than the one before, and each hit louder, until the first gap. Then it comes down again. This goes on until the key is let go.
5. A key that is let go stops its ball at once.

Each key has a ball of its own, so a chord is several balls. Eight balls can bounce at once.

A new Bouncing ball holds its first gap in beats, as a new arpeggiator holds its step: one beat. With the bounce at 0.75 the whole fall then lasts one bar, at any tempo.

## 3. The settings

| # | Setting | Range | New module | What it does |
|---|---|---|---|---|
| 0 | first gap | 20 to 4000 ms | 500 ms, held as 1 beat | The time from the first hit to the second |
| 1 | bounce | 0.3 to 0.98 | 0.75 | Each gap is this much of the one before. A ball that bounces well is near 1 |
| 2 | shortest gap | 5 to 500 ms | 30 ms | The limit: no gap is shorter |
| 3 | loop | off, on | off | On: at the limit the ball goes back to the first gap, and so on until the key is let go |
| 4 | fade | 0 to 1 | 0.5 | How much quieter the hits get as the gaps get shorter |
| 5 | length | 0.05 to 1 | 0.5 | How long each note lasts, as a part of its gap |

The number of hits before the limit, with a first gap of 500 ms and a shortest gap of 30 ms: 10 at a bounce of 0.75, 27 at 0.9, 55 at 0.95.

## 4. Tests

- A key plays its note at once, then again after the first gap, and each gap after that is the one before times the bounce.
- No gap is shorter than the shortest gap. With loop off the ball rests there.
- With loop on the gaps grow again to the first gap and then shrink again, until the key is let go.
- A key that is let go stops its ball, and lets go of the note that sounds.
- The fade: the hits get quieter with the gaps, and louder again on the way back. With no fade every hit is as hard as the key.
- The length of a note is a part of its gap.
- Two keys are two balls, each from the moment of its key.
- A change of the first gap while a ball bounces keeps as much of the gap as was left: this is a change of tempo.
- In the program: a new one holds its first gap in beats, and it plays a module along a note link.

## 5. Not built

- A change of pitch with each hit, as the delay of Audacity has.
- A ball that goes on at the shortest gap as a roll.
- A set number of hits that are fitted into a set time.
- Chance.

## Sources

- [1] https://en.wikipedia.org/wiki/LP5
- [2] https://www.bonedo.de/artikel/welche-software-tools-setzte-aphex-twin-ein/
- [3] https://www.researchgate.net/figure/Waveform-of-excerpt-from-Bucephalus-Bouncing-Ball-Aphex-Twin-1997_fig1_376698150
- [4] https://www.generativeart.com/on/cic/ga2001_PDF/collins.pdf
- [5] https://repo.fo.am/zzkt/rsc3/raw/branch/main/doc-schelp/Help-3.12.2/Classes/WarpCutProc1.html
- [6] https://gearspace.com/threads/how-to-produce-this-effect-bouncing-ball-by-aphex.720460/
- [7] https://arxiv.org/pdf/physics/0210092
- [8] https://labo.msc.u-paris.fr/~falcon/EPJB98a/EPJB98a.pdf
- [9] https://en.wikipedia.org/wiki/Coefficient_of_restitution
- [10] https://hypertextbook.com/facts/2006/restitution.shtml
- [11] https://h1data.github.io/m4l
- [12] https://steinberg.help/cubase_plugin_reference/v9/en/_shared/topics/plug_ref/midi_echo_r.html
- [13] https://www.soundonsound.com/techniques/exploring-cubases-bundled-midi-plug-ins
- [14] https://www.audacityteam.org/manual/effects/delay-and-reverb/delay
- [15] https://www.sinevibes.com/media/dispersion/Dispersion%20v2%20User%20Manual.pdf
- [16] https://www.befaco.org/burst-2/
- [17] https://www.bitwig.com/userguide/latest/operators/
- [18] https://isotonikstudios.com/wp-content/uploads/G-Delay.pdf
