# Windows plugins on Linux, through Wine

Asked for on 2026-12-31: "can you look at the logistics of implementing a way of loading Windows VST files in Linux - presumably, this would require wine to be installed on the machine"

This note says what was there, what was tried, which ways there are, and what each costs. Sections 1 to 8 are the study, as it was written before anything was built. The user chose way C on the same day. Section 9 says what was built, and how.

## 1. The short answer

- Yes: every way needs Wine on the machine. The program can find out if Wine is there, and offer Windows plugins only then.
- A Windows plugin cannot be loaded into a Linux program. It must run in a Windows program, which Wine runs. That program is a bridge: it hosts the plugin, and the Linux program sends it the sound and gets the sound back.
- Half of such a bridge is in the source already. Pull request 4 added a bridge for 32-bit VST2 plugins, and its Linux side starts that bridge with Wine. Only a build on Windows with the MSVC compiler makes the bridge program, so no download has it.
- On 2026-12-31 that bridge was built here with MinGW as a 64-bit program, and the Linux program played a song through a 64-bit Windows VST2 plugin under Wine (section 3).
- There are three ways (section 4). I recommend way B first (Windows VST2 plugins of both sizes, a small piece of work), then way C (VST3 too, a larger piece of work). Way A (yabridge) needs no code, and I would not build on it.

## 2. What the program has today

- On Linux it hosts VST3, CLAP, LV2, LADSPA and VST2 plugins that are made for Linux.
- From pull request 4, in `crates/noot-plugins`:
  - `scan.rs` lists a `.dll` on Linux when it is a 32-bit VST2 plugin of Windows.
  - `vst2_32.rs` starts `wine vst2-bridge32.exe <port> Z:<plugin>` for it. The two sides talk over two TCP connections on the computer itself: one for the sound, one for the rest. There is one bridge process for each plugin.
  - `bridge32/bridge32.c` is the bridge: 409 lines of C. It loads the plugin, plays it, and shows the window of the plugin as a window of its own.
  - `build.rs` builds the bridge only for Windows with MSVC. The README says so: "On Linux the bridge needs Wine, and the file from that build."
- The program has a second bridge of its own, for Linux plugins that are to run in a process of their own (`bridge.rs`). It works for every kind of plugin. Its two sides share memory for the sound, and wake each other with a call that only Linux has.
- The program for Windows hosts VST3 and 64-bit VST2 plugins. It runs under Wine: each release is tried that way. On 2026-12-25 it showed the window of Surge XT under Wine.
- A plugin window on Linux is an X11 window, also when the program itself runs under Wayland.

## 3. What was tried on 2026-12-31

All of it ran on this machine, with Wine 12.0-rc2, with a Wine prefix of its own in a scratch folder, and with no screen. The changes were throwaway changes in a scratch copy. Nothing of it is in the source.

**The bridge of the pull request, as a 64-bit program.**

- `bridge32.c` builds with MinGW for 64 bits as it is, with no warning. The program is 132 kB.
- Two lines of the Linux side were changed, so that a 64-bit `.dll` goes to the bridge too.
- The plugin was the VST2 plugin of the tests of this project, built for Windows ("Test old gain").
- The Linux program lists it: "Test old gain - Noot tests". The listing took 3.7 seconds, with the start of Wine.
- The Linux program renders a song in which a synth plays through it. All 384,000 frames of the song are the same, sample for sample, as with the same plugin built for Linux.
- One fault showed: after the end of the song, the sound through the bridge is silent. The render with the Linux plugin goes on for 0.67 seconds, with the release of the synth. The cause was not looked for.
- No window was tried, and no plugin of another maker.

**How fast a Windows program under Wine answers a Linux program.** A small program for Windows was written for this. It gets 4 bytes and sends 4 bytes back, 20,000 times. The full check ran at the same time, so the machine was busy.

| Connection | Middle | 99 of 100 under | Worst |
|---|---|---|---|
| Linux to Linux, pipes (for comparison) | 8 us | 15 us | 1334 us |
| Wine, standard input and output | 8 us | 14 us | 958 us |
| Wine, named pipes of Linux | 9 us | 13 us | 90 us |
| Wine, TCP on the computer (as the bridge has it) | 49 us | 114 us | 5154 us |

- A Windows program under Wine can open a named pipe of Linux as a file (`Z:\...`), and it is as fast as a pipe between two Linux programs.
- TCP is six times slower, and its worst case was 5 ms. A block of 256 frames at 48 kHz is 5.3 ms long, so such a case is a dropout.
- Shared memory works: the Windows program mapped a file in `/dev/shm`, and the Linux side read what it wrote there (20,500 of 20,500 counts).

## 4. The three ways

### A. yabridge: no code in this program

yabridge is a program of another maker (GPL-3). The user installs it. It makes a small Linux plugin for each Windows plugin, in `~/.vst3/yabridge`, `~/.vst/yabridge` and `~/.clap/yabridge`. This program scans those folders already, so the plugins are in its list with no change.

- For: VST2, VST3 and CLAP, 32 and 64 bits. Many people use it.
- Against: it is not in our hands. Its notes say that its last release (5.1.1, November 2024) does not work with Wine 9.22 and Wine 10: the mouse is off in the plugin window. A fix is in its source and in no release. What users report with Wine 11 is mixed. This machine has Wine 12.0-rc2.
- Against: its licence does not let us put it into the download. The user must install it and run its tool after each new plugin.
- Not tried here. A trial needs a download of yabridge, and a run of it.
- Work for us: a trial, and a section in the manual. Half a session.

### B. The bridge of the pull request, for both sizes: VST2 only

Build the bridge that is there with MinGW, for 64 bits and for 32 bits, and give it to the Linux program.

- `build.rs` builds the bridge with MinGW too, when MinGW is there. `downloads/make.sh` has MinGW already, for the Windows download.
- The Linux side takes a 64-bit `.dll` too, and picks the bridge of the right size.
- The bridge is 132 kB. It can be inside the Linux program, which writes it to its cache folder when it is first needed. So the download stays one file.
- The settings get the Wine program and the Wine prefix (section 5).
- The fault of section 3 must be found.
- The sound goes over TCP, as now. That is good enough to start with. Later the sound can go over named pipes, which is a small change on both sides.
- For: a small piece of work, about one session. The many old free VST2 plugins for Windows then work on Linux.
- Against: no VST3. A 32-bit bridge needs the 32-bit MinGW compiler on the machine that builds (`gcc-mingw-w64-i686`), which this machine does not have.
- The code of the bridge is by the author of pull request 4. It was not reviewed by me.

### C. One host program for Windows plugins of every kind

Use the second bridge (`bridge.rs`), which works for every kind of plugin, across Wine. The Windows side is a small program built from `noot-plugins` for Windows, which hosts VST3 and VST2 there already.

- The Linux side talks to it over named pipes and shares the sound through a file in `/dev/shm`. The probe of section 3 shows that both work and are fast.
- The call that wakes the other side today (futex) cannot be used: it is a call of Linux, which a Windows program has no way to make. The source of Wine 12 shows that Wine catches a Windows program that makes it all the same (read, not tried). The named pipes take its place.
- The Windows side of `bridge.rs` does not exist: the bridge is for Linux only. It must be written with the calls of Windows.
- The host program is built with MinGW and travels inside the Linux program, as in way B. It is larger: a few MB.
- For: VST3 and VST2 through one bridge, with shared memory and fast wake-ups. A crash of a plugin does not stop the program.
- Against: two to three sessions, and more to try than in way B. 32-bit plugins need a 32-bit build of the host program, which can come later.

## 5. What every way of our own needs (B and C)

- **Wine on the machine.** The program looks for `wine` on the path, and the settings can name another one. With no Wine, a Windows plugin is listed as "needs Wine", or not listed.
- **The Wine prefix.** The installer of a plugin puts its files into a prefix, most often `~/.wine`. The program must use the prefix that the plugins are in, or their licences and presets are not found. So: a setting, which starts as the usual prefix. The first start of Wine in a new prefix can take half a minute.
- **Where the plugins are.** In the prefix: `drive_c/Program Files/Common Files/VST3`, `drive_c/Program Files/VstPlugins`, `drive_c/Program Files/Steinberg/VstPlugins`, the same under `Program Files (x86)`, and the folders that the user adds.
- **The scan.** To learn the name of a plugin, the bridge must load it. A start of the bridge took about two seconds here, with the start of Wine. The program keeps what it found, as it does for the other plugins, so only a new file costs that time.
- **Windows.** The window of a plugin is a window of the bridge, which Wine shows. It is a window of its own, as the plugin windows on Linux are now. It cannot be put inside the window of the program under Wayland: Wine has no way to do that today. Under X11 it can be done, and it is what breaks in yabridge with new versions of Wine. I would leave it a window of its own.
- **The sound thread.** Wine gives no thread a realtime priority. The Linux program can give it to the thread of the bridge from outside (not tried). Without it, a busy machine can give dropouts.
- **32 bits.** Wine 11 and newer run a 32-bit Windows program with no 32-bit Linux libraries. A plain Windows program, as our bridge is, is what works there. The 32-bit part of yabridge does not.
- **Copy protection.** Some plugins do not run under Wine, whatever the host is: those with iLok, some of Waves and iZotope. Plugins with a serial number or a licence file mostly run.
- **Licences.** The bridge is code of this project. The layout of VST2 in it is written by hand, with no file of Steinberg. The VST3 interfaces are under the MIT licence since VST 3.8 (October 2025).
- **Tests.** The full check has no Wine. The tests of the bridge run by hand under Wine, as the tests of the Windows code do.
- **Projects.** A Windows plugin has the same id on Linux through the bridge as in the program for Windows. A project with it opens on both.

## 6. What I recommend

1. Way B first. It is about one session, most of the code is there, and the probe shows that it works. It gives Windows VST2 plugins on Linux, 64-bit at once and 32-bit when the 32-bit compiler is on the build machine.
2. Then way C for VST3, when way B has been used for a while and its limits are known.
3. Way A in the manual only, as a thing that a user can do today.

## 7. Questions

1. Which way first: B, C, or only a trial of A?
2. The Wine prefix: is the usual one (`~/.wine`, or what `WINEPREFIX` names) right as the default, with a setting for another?
3. Can the bridge program be inside the Linux program, so that the download stays one file?
4. For 32-bit plugins: can `gcc-mingw-w64-i686` be installed on this machine, or do 32-bit plugins wait?
5. For a trial of way A: can I download yabridge and run it here, in a scratch folder with a Wine prefix of its own?

The answers, on 2026-12-31: "1. C.  2. Yes. 3. Yes 4. that's installed now. 5. n/a". So: way C, the usual prefix with a setting for another, the host inside the Linux program, 32-bit plugins too, and no trial of yabridge.

## 8. Sources

Read on 2026-12-31 by a research agent. The facts about yabridge and Wine above are from these.

- yabridge: `github.com/robbert-vdh/yabridge` (README, `docs/architecture.md`, CHANGELOG, issues 382, 406, 409, 411).
- Other bridges: `github.com/osxmidi/LinVst`, `github.com/falkTX/Carla`, `github.com/psycha0s/airwave`.
- Wine: the source at `github.com/wine-mirror/wine` (tag wine-11.0 and master), the notes of Wine 10.0 and 11.0, the Wine bugs 57603, 58377, 54635.
- VST3 licence: `steinbergmedia.github.io/vst3_dev_portal/pages/VST+3+Licensing/VST3+License.html`.
- GPL and separate programs: `gnu.org/licenses/gpl-faq.html#MereAggregation`.

## 9. What was built (way C, S6.110)

### The parts

- **The host.** `crates/noot-plugins/src/bin/host-plugin.rs`, built for Windows. It is the same small program that the tests run on Linux as the process of a plugin. There are two builds of it: `x86_64-pc-windows-gnu` for 64-bit plugins and `i686-pc-windows-gnu` for 32-bit plugins. It hosts VST3 and VST2 with the code of the program for Windows (`vst3.rs`, `vst2.rs`).
- **The side of Linux.** `crates/noot-plugins/src/wine.rs`: which files are for Windows, where they are in a prefix, which Wine runs the host, and where the host is.
- **The way between them.** `bridge.rs` and `bridge/room.rs`: the questions and answers of the main thread, and the memory with the sound, as for a Linux plugin in a process of its own.

### How the program reaches the host

- A program for Windows cannot be handed a socket or memory by the program that starts it. So the Linux program makes a folder in `/dev/shm` (`noot-plugin-<process>-<count>-pipes`, for the user only) with four named pipes and one file, and tells the host the folder.
- The pipes `asks` and `answers` carry the questions and the answers of the main thread: JSON with a length before it. The first message is what the plugin is like. A command line of Windows is too short for that.
- The file `room` is the memory that both see: the sound, the notes, the settings that are set and those that moved. The host opens it as a file mapping. Its layout is the same for 32 and for 64 bits, and the build checks its size.
- The pipes `asked` and `done` carry one byte for each chunk of sound: the audio thread of the program wakes the audio thread of the host, and the other way round.
- The folder is taken away when the host has opened what is in it. Both sides keep what they opened.
- The host turns the Linux paths that it is given into paths of Windows with `wine_get_dos_file_name`, which Wine has in its `kernel32`.

### How a host ends

- With Wine 10 and newer, the program `wine` is not the host. It starts the host as a process that is no child of noot, and waits for it. So noot finds the host by the folder in its command line, holds it with `pidfd_open`, and ends it through that.
- When the program has gone, the pipes say so, and the host ends by itself. If the plugin stands still, the host ends two seconds later.
- The host does not take a plugin out of the process. It ends at once, with `TerminateProcess`: a plugin for Windows can stand still or crash when it is unloaded.
- A host that looks at a plugin file ends by itself after 60 seconds, also when nobody waits for it any more.

### Finding plugins

- A file is for Windows if it starts as a program for Windows does (`MZ`, then the header `PE`). The header says if it is for x86-64 or for x86. A VST3 folder is for Windows if it has `Contents/x86_64-win` or `Contents/x86-win` and no library for Linux.
- The folders of a prefix are in `wine::folders_in`. Their names are matched in any case, as Windows does.
- The host loads a file and writes down its plugins (`--describe-plugin`). A file that crashes there is listed with the reason, as for a Linux plugin.
- Before the first plugin, Wine is started once with nothing to do, for up to three minutes. So the long first start of Wine does not count as a plugin that does not load.
- Files for Windows come last in the list. Where two files have a plugin with the same id, the first counts: the one for Linux.

### The window, and the priority of the sound

- The window is that of the program for Windows, as a window of its own. Under Wine it is a window with an owner that is never shown, with a frame to change its size by and no button to put it away. Wine tells the window manager that such a window is a dialog, so a window manager that tiles lets it float. This was found with a probe of seven window styles in the Umbriel compositor.
- Wine names the threads of Linux as the program for Windows names them. The thread of the host that plays the sound is `noot-sound`. After the plugin has started, noot asks for real-time scheduling for that thread: the system first, then RealtimeKit (`MakeThreadRealtimeWithPID`).

### The hosts inside the program

- `crates/noot-plugins/build.rs` copies the two files that `NOOT_WINE_HOST_64` and `NOOT_WINE_HOST_32` name into the build, and `wine.rs` takes them in with `include_bytes!`. With no variable, the file is empty, and the program says that this build cannot host plugins for Windows.
- At the first use the program writes the host into `~/.cache/noot/hosts/<sum>/`. Each build of the host has a folder of its own.
- A folder named in `NOOT_WINE_HOSTS` comes before the hosts inside the program.
- `downloads/make.sh` builds the two hosts first, in the profile `dist`: about 0.6 MB each.

### Tests

- With no Wine, in `./check.sh`: every test of `tests/bridge.rs` runs through the named pipes too, with the host built for Linux. A host that stands still and was started by another program is ended (two scripts stand for Wine). `tests/windows_plugins.rs`: which files are for Windows, the folders of a prefix, and a file that waits for Wine. `noot-io/tests/rt.rs`: real-time scheduling for a thread of another program.
- With Wine, by hand: `tests/wine.rs`, six tests, each for 64 and for 32 bits. `noot-io/tests/window_dialog_win.rs` for the window. The README says how to run them.

### What was tried, on 2026-12-31 with Wine 12.0-rc2

- The six tests of `tests/wine.rs` pass, with a Wine prefix in a scratch folder and no screen.
- The Linux program rendered a song through the 64-bit VST2 test plugin for Windows. The file is the same, byte for byte, as with the plugin for Linux.
- Surge XT 1.3.4 for Windows (VST3, 64-bit): the first look at its two files took 1.5 seconds. A module was made in 0.3 seconds with no screen, and in about 2 seconds on a desktop. Two seconds of sound took 57 ms to play. Its state has 50,247 bytes. Its window drew the start patch on a desktop that nobody sees. In Umbriel 1.1.0 with no screen the window floated, at 913 by 569.
- The thread `noot-sound` of the host got real-time scheduling from RealtimeKit.

### Limits, and what is not done

- The main thread waits while a host starts.
- Only VST3 and VST2. No CLAP plugins for Windows.
- The window cannot be inside the window of the program.
- A Wine before version 10, where `wine` is the host itself, was not tried. The code does not count on either.
- No plugin with an installer, an account or a licence was tried. `design/PLUGINS_TO_TRY.md` is the list for that.
