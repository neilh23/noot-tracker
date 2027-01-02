noot (NootTracker)

A modular music studio with a tracker at its heart.

This folder holds the program as one file. Nothing is installed, and no other file has to
be beside the program.

To start it on Linux:

    ./noottracker

The program needs glibc 2.35 or newer (Ubuntu 22.04, Debian 12 and later) and the ALSA
library, which a desktop has.

To start it on Windows:

    noottracker.exe

Of the plugins, the program for Windows hosts VST3 and 64-bit VST2. With no folder named,
it keeps its settings in a folder "noot" in the folder it is started from. To name a folder, start
it with --config and the folder.

The program for Linux also hosts VST3 and VST2 plugins for Windows, 64-bit and 32-bit, if
Wine is installed.

    noottracker --help       lists the other options.
    noottracker --version    says which version this is.

Until version 1.0.0, a module can change from one version to the next. A song that was made
with an older version can then sound different, or not play as it did.

The source, the manual and a tour of the program are in the project that this file comes
from. Read its README first: it says what works and what does not.

The program is under the Apache License, version 2.0: see the files LICENSE and NOTICE.
The fonts, the word list and the Rust libraries inside it are the work of others. Their
licences are in the file THIRD-PARTY.txt.
