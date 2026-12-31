# The 20 most popular free VST plugins, to try with noot

Asked for on 2026-12-31: "can you do some research an compile a list of the 20 most popular free VST plugins, I'd like to manually try these all with noot"

This is a list to work through by hand. Nothing in it was tried with noot yet, but for Surge XT (section 5). Write what you find into the table of section 4.

## 1. How the list was made

- A research agent read 20 lists of "the best free plugins" from 20 publishers, on 2026-12-31. Most are from 2026. The sources are in section 6.
- A plugin counts once for each publisher that names it. The list is in the order of that count.
- Ten plugins were named by 5 publishers each. Five of them have the places 16 to 20: those that the newer lists name more often. The other five are the first of the runners-up.
- The agent read the lists through a tool that gives a summary of a page. A name can be missed that way. What it could not confirm is in section 7.

Three things to know first:

- **Spitfire LABS is gone.** It was withdrawn on 2026-10-31, and there is no installer of it any more. Its free sounds are in Splice INSTRUMENT now. Place 5 is INSTRUMENT: 3 lists name it, and 9 older lists name LABS.
- **Eight of the 20 have a build for Linux** (places 1, 2, 4, 9, 12, 18, 19, 20). For these there are two things to try: the plugin for Linux, and the plugin for Windows under Wine.
- **Six want an account or a program that installs them** (places 5, 10, 13, 14, 15, 17). These are the ones most likely to fail under Wine. Komplete Start and iZotope Vinyl have the worst reports.

## 2. The list

"Lists" is how many of the 20 publishers name the plugin. "Linux" is whether the maker has a build for Linux.

| # | Plugin | Maker | What it is | For Windows | Linux | Account | Lists |
|---|---|---|---|---|---|---|---|
| 1 | TDR Nova | Tokyo Dawn Labs | Dynamic equaliser | VST2, VST3, 32 and 64 bits | Yes | No | 16 |
| 2 | Vital (Basic) | Vital Audio | Wavetable synth | VST2, VST3, CLAP, 64 bits | Yes | Yes, to download | 15 |
| 3 | Valhalla Supermassive | Valhalla DSP | Reverb and delay | VST2, VST3, 64 bits | No | No | 15 |
| 4 | Surge XT | Surge Synth Team | Hybrid synth | VST3, CLAP, 64 bits | Yes | No | 15 |
| 5 | Splice INSTRUMENT (free part) | Splice | Sample instrument, with the LABS sounds | VST3 | No | Yes | 12 |
| 6 | OTT | Xfer Records | Multiband compressor | VST2, VST3 | No | No | 10 |
| 7 | SPAN | Voxengo | Spectrum analyser | VST2, VST3, 32 and 64 bits | No | No | 9 |
| 8 | TDR Kotelnikov | Tokyo Dawn Labs | Bus compressor | VST2, VST3, 32 and 64 bits | No | No | 7 |
| 9 | Dexed | Digital Suburban | FM synth, as the DX7 | VST3, CLAP, 64 bits | Yes | No | 7 |
| 10 | Saturation Knob | Softube | Saturation | VST2, VST3, 64 bits | No | Yes, and iLok | 7 |
| 11 | Youlean Loudness Meter 2 | Youlean | Loudness meter | VST2, VST3, 64 bits | No | No | 7 |
| 12 | TyrellN6 | u-he | Analogue-style synth | VST3, 32 and 64 bits, CLAP | Yes | No | 6 |
| 13 | Kilohearts Essentials | Kilohearts | 30 small effects | VST2, VST3, 64 bits | No | Yes | 6 |
| 14 | MFreeFXBundle | MeldaProduction | 38 effects | VST2, VST3, CLAP, 64 bits | No | Not confirmed | 6 |
| 15 | Komplete Start | Native Instruments | Instruments and effects, with Kontakt Player | Not confirmed | No | Yes | 6 |
| 16 | Krush 1.3.0 | Tritik | Bit crusher | VST2, VST3 | No | No | 5 |
| 17 | Vinyl | iZotope | Lo-fi and record noise | VST2, VST3 | No | Yes, a serial number | 5 |
| 18 | Helm 0.9.0 | Matt Tytel | Subtractive synth | VST2, VST3, 32 and 64 bits | Yes | No | 5 |
| 19 | CHOW Tape Model | Chowdhury DSP | Tape saturation | VST2, VST3, CLAP, 64 bits | Yes | No | 5 |
| 20 | Decent Sampler | Decent Samples | Sample player | VST2, VST3, CLAP, 32 and 64 bits | Yes | An e-mail address | 5 |

The first of the runners-up, with 5 or 4 lists each: Rough Rider 3 (Audio Damage, compressor, has a build for Linux), TAL-NoiseMaker (TAL Software, synth, has a build for Linux), Ample Guitar M Lite (Ample Sound), TAL-Reverb-4 (TAL Software), BBC Symphony Orchestra Discover (Spitfire Audio), Valhalla FreqEcho (Valhalla DSP), Deelay (Sixth Sample), MT Power Drum Kit 2.

## 3. Where each one is, and what is known of it under Wine

"Wine" is what others report of the plugin for Windows on Linux. Most of these reports are about yabridge, another way to run such plugins, so they tell only whether the plugin itself runs under Wine.

1. **TDR Nova.** `https://www.tokyodawn.net/tdr-nova/`. A zip with a setup program, or a zip with the plain `.dll` and `.vst3` files. For Linux: a `tar.gz` with VST2 and VST3. Wine: set "Continuous Drag" to "Linear" in the plugin if the knobs jump.
2. **Vital.** `https://vital.audio/#getvital`. An installer, after a free account. The plugin asks to log in. "Work offline" goes past that, but then the presets are not fetched. Wine: nothing found.
3. **Valhalla Supermassive.** `https://valhalladsp.com/shop/reverb/valhalla-supermassive/`. An installer. No copy protection. Wine: one report that the Valhalla reverbs work well.
4. **Surge XT.** `https://surge-synth-team.org/surge-xt/`. A setup program, a zip to carry about, or a zip with the plugins only. For Linux: deb, rpm, tar.gz. Wine: see section 5.
5. **Splice INSTRUMENT.** `https://splice.com/instrument`. Its own installer, or the Splice program. It logs in through the browser and needs the internet. Wine: nothing found. Expect trouble.
6. **OTT.** `https://xferrecords.com/freeware`. One setup program, no account. Wine: nothing found.
7. **SPAN.** `https://www.voxengo.com/product/span/`. A setup program, no account. Wine: turn on "Radial knob mode" if the knobs jump.
8. **TDR Kotelnikov.** `https://www.tokyodawn.net/tdr-kotelnikov/`. The same two zips as Nova. Wine: as Nova.
9. **Dexed.** `https://asb2m10.github.io/dexed/`. A setup program or a plain zip. For Linux: a zip with VST3 and CLAP. Wine: nothing found.
10. **Saturation Knob.** `https://www.softube.com/saturationknob`. Softube Central or an installer. It needs a Softube account and an iLok account, with no dongle. Wine: one report that iLok works. Not confirmed for Softube Central.
11. **Youlean Loudness Meter 2.** `https://youlean.co/download-youlean-loudness-meter/`. A zip with an installer and a folder of the plain files. Wine: one report that it works, one that it does not always.
12. **TyrellN6.** `https://u-he.com/products/tyrelln6/`. A zip with a setup program. For Linux: a `tar.xz` with a script (a beta). Wine: nothing found.
13. **Kilohearts Essentials.** `https://kilohearts.com/products/kilohearts_essentials`. An installer that fetches the plugins, or one zip of 3.8 GB. Free with an account: the first run asks for a link from an e-mail or a key. Wine: a report of a leak of file handles with `WINEESYNC`. Nothing found on the installer.
14. **MFreeFXBundle.** `https://www.meldaproduction.com/MFreeFXBundle`. A program (MPluginManager) fetches the plugins. Wine: the maker says it is possible and needs the TrueType fonts of Microsoft. One report: the manager ran on Wine 9.0 and 11 and stood still on 11.7. Turn off GPU acceleration in the plugins.
15. **Komplete Start.** `https://www.native-instruments.com/en/products/komplete/bundles/komplete-start/`. Installed by Native Access. Wine: hard. Native Access needs .NET and more in the prefix, and reports of Kontakt 7 differ.
16. **Krush 1.3.0.** `https://www.tritik.com/product/krush/`. One setup program, no account. It is the old free version: Krush 2 is paid. Wine: nothing found.
17. **Vinyl.** `https://www.izotope.com/en/products/vinyl.html`. It wants a serial number. Wine: reports say that iZotope plugins cannot be authorised under Wine.
18. **Helm 0.9.0.** `https://tytel.org/helm/downloads/`. An `.msi` file. Pay what you want, also nothing. For Linux: a `.deb` from 2017. Wine: nothing found.
19. **CHOW Tape Model.** `https://chowdsp.com/products.html#tape`. A setup program. For Linux: a `.deb`. Wine: nothing found.
20. **Decent Sampler.** `https://www.decentsamples.com/product/decent-sampler-plugin/`. An installer or a zip with no installer, for an e-mail address. For Linux: VST2, VST3 and CLAP. One report: its BROWSE menu can crash it on Linux, and FILE > Load works.

One note for many of them: a plugin made with JUCE can stop drawing its window under Wine. DXVK in the prefix is what others suggest for that.

## 4. What to try, and where to write it down

For a plugin for Windows:

1. Install it with Wine into the prefix that noot uses (the Settings tab shows the prefix, under PLUGINS). A zip with plain files: put the `.vst3` into `drive_c/Program Files/Common Files/VST3` of the prefix, or the `.dll` into `drive_c/Program Files/VstPlugins`.
2. In noot, press "Look again" on the Settings tab. The file is in the list under PLUGINS, with its plugins or with why it is not used.
3. Add the plugin as a module. Play notes into an instrument, or send sound through an effect.
4. Open its window. Move a knob there, and move a setting of the module in noot.
5. Save the project, close noot, and open the project again. The sound is the same.

For a plugin for Linux, the steps are the same, with the file in `~/.vst3`, `~/.vst` or `~/.clap`.

| # | Plugin | Kind tried (VST3, VST2; Windows, Linux) | Found | Sounds | Window | Kept in the project | Notes |
|---|---|---|---|---|---|---|---|
| 1 | TDR Nova | | | | | | |
| 2 | Vital | | | | | | |
| 3 | Valhalla Supermassive | | | | | | |
| 4 | Surge XT | | | | | | |
| 5 | Splice INSTRUMENT | | | | | | |
| 6 | OTT | | | | | | |
| 7 | SPAN | | | | | | |
| 8 | TDR Kotelnikov | | | | | | |
| 9 | Dexed | | | | | | |
| 10 | Saturation Knob | | | | | | |
| 11 | Youlean Loudness Meter 2 | | | | | | |
| 12 | TyrellN6 | | | | | | |
| 13 | Kilohearts Essentials | | | | | | |
| 14 | MFreeFXBundle | | | | | | |
| 15 | Komplete Start | | | | | | |
| 16 | Krush 1.3.0 | | | | | | |
| 17 | Vinyl | | | | | | |
| 18 | Helm 0.9.0 | | | | | | |
| 19 | CHOW Tape Model | | | | | | |
| 20 | Decent Sampler | | | | | | |

## 5. What was tried already

Of the 20, only Surge XT was tried by the builder, on 2026-12-31. It was version 1.3.4 for Windows, as a VST3 plugin of 64 bits, with Wine 12.0-rc2 and a Wine prefix in a scratch folder. Nobody listened to it: the trial measured the sound and looked at a picture of the window.

| What | Result |
|---|---|
| Found | Yes. The first look at its two files ("Surge XT" and "Surge XT Effects") took 1.5 seconds. It has 774 settings, and 395 of them are not zero |
| Sounds | Yes. One note gave a peak of 0.5. No part of the sound was missing |
| Window | Yes. It opened on a desktop that nobody sees, and the picture shows the whole plugin with its start patch. In Umbriel 1.1.0 it floated, at 913 by 569 |
| Kept in the project | Its state has 50,247 bytes, and the module took it. Nobody saved a project and opened it again |
| Time to add the module | 0.3 seconds with no screen, about 2 seconds on a desktop |

Not tried with Surge XT: the mouse and the keys in its window, a change of patch in its window, and a long song.

Tried with the small test plugins of the project, not with a plugin of the list:

- VST3 and VST2, 64-bit and 32-bit: found, same sound as the same plugin for Linux, settings and state kept.
- The whole program played a project through the VST2 test plugin for Windows, with a window and with none. Nothing was left running after it.

So the first thing that the list can show is new: a 32-bit plugin of another maker, a plugin with an installer, and a plugin that asks for an account.

## 6. Sources

All read on 2026-12-31 by a research agent. One count for each publisher.

1. Bedroom Producers Blog, "Free VST Plugins", 2026-12-07: `https://bedroomproducersblog.com/free-vst-plugins/`
2. Attack Magazine, 2026-02-18: `https://www.attackmagazine.com/reviews/the-best/the-best-free-plugins-for-2026/`
3. Plugin Boutique, 2026-12-07: `https://www.pluginboutique.com/articles/2057-Free-VST-Plugins-You-Should-Actually-Get`
4. LANDR, 2026-12-15: `https://blog.landr.com/free-vst-plugins`
5. Output, 2026-10-02: `https://output.com/blog/best-free-vst-plugins`
6. Amped Studio, 2025-12-23: `https://ampedstudio.com/blog/best-free-vst-plugins/`
7. Dubspot, 2026-10-09: `https://blog.dubspot.com/best-free-vst-plugins-2026`
8. KVR Audio, the charts of its members: `https://www.kvraudio.com/plugins/best-free-instrument-plugins` and `https://www.kvraudio.com/plugins/effects/free/most-owned`
9. MusicRadar, 2022-10-19 and 2023-06-12: `https://www.musicradar.com/news/best-free-music-software`
10. EDMProd, 2026-12-10: `https://www.edmprod.com/free-vst-plugins/`
11. Soundbrenner, 2025-01-05: `https://www.soundbrenner.com/blogs/articles/10-best-free-vsts`
12. Splice, 2026-01-06: `https://splice.com/blog/free-plugins-instruments-effects/`
13. Mastering The Mix, 2024-06-13: `https://www.masteringthemix.com/blogs/learn/top-free-plugins-for-music-producers-in-2024`
14. Editors Keys, 2026-09-07: `https://www.editorskeys.com/blogs/news/5-best-free-vst-plugins-for-music-producers-in-2026`
15. Unison, 2024-01-19: `https://unison.audio/best-free-vst-plugins/`
16. Equipboard, a count of what Reddit recommends, 2025-10-05: `https://equipboard.com/posts/top-5-free-vst-plugins`
17. Hyperbits, 2026-03-07: `https://hyperbits.com/blog/free-plugins/`
18. Born To Produce, 2026-05-07: `https://www.borntoproduce.com/blogs/blog/best-free-vst-plugins-2026`
19. Titan Audio, 2026-11: `https://titanaudio.io/blog/best-free-vst-plugins-music-production-2026`
20. MusicProductionWiki, 2026-05: `https://musicproductionwiki.com/articles/best-free-vst-plugins`

On LABS: `https://support.spitfireaudio.com/en/articles/12247087-what-is-splice-instrument-and-what-is-happening-to-labs`.

On Wine: the README of yabridge (`https://github.com/robbert-vdh/yabridge/blob/master/README.md`), `https://eetusuikkanen.github.io/linuxmusicproduction/windowsplugins`, `https://www.kvraudio.com/forum/viewtopic.php?p=9236294` (Melda), `https://discourse.ardour.org/t/kontakt-player-on-linux/109638`, `https://discourse.ardour.org/t/how-do-i-analyze-lufs-live-in-ardour-underlinux/108426` (Youlean).

## 7. Not confirmed

- The lists were read through a tool that gives a summary of a page. A name can be missed or misread.
- Reddit could not be read. What its users recommend is in the list only through Equipboard and the charts of KVR.
- The pages of Komplete Start, iZotope Vinyl, Valhalla and Spitfire refused the tool. Their addresses are from search results and from KVR.
- Vital: the kind of its installer, and whether the account rule of 2020 still holds.
- Valhalla Supermassive: the kind of its installer.
- Splice INSTRUMENT: whether the free part works with no login.
- OTT and Krush: whether they are 32-bit, 64-bit or both.
- SPAN: that one installer has both sizes (from the name of the file).
- Saturation Knob: whether Softube Central and iLok work under Wine.
- Kilohearts: whether its installer runs under Wine.
- MFreeFXBundle: whether the free plugins want a login.
- Komplete Start: what is in it now, and its formats.
- Vinyl: how it is installed now.
- The word "free" for the closed plugins: their pages say free and point to a licence that was not read.
