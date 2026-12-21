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

The program for Windows was tried under Wine only, never on a Windows machine, and it hosts
no plugins. With no folder named, it keeps its settings in a folder "noot" in the folder it
is started from. To name a folder, start it with --config and the folder.

    noottracker --help    lists the other options.

The source, the manual and a tour of the program are in the project that this file comes
from. Read its README first: it says what works and what does not.

The program is under the Apache License, version 2.0: see the files LICENSE and NOTICE.
The fonts, the word list and the Rust libraries inside it are the work of others. Their
licences are in the file THIRD-PARTY.txt.
