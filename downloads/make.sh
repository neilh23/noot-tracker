#!/bin/sh
# Makes the two files of this folder again: the program for Linux and the program for
# Windows, each packed with the licence and the notices. Run it from the top folder of the
# project:
#
#     sh downloads/make.sh
#
# It needs what a build for Windows needs: see "For Windows" in the README.
set -e
mkdir -p "${CARGO_TARGET_DIR:-target}"
target=$(cd "${CARGO_TARGET_DIR:-target}" && pwd)
cargo_home=${CARGO_HOME:-$HOME/.cargo}

# The names of the folders of this machine are kept out of the programs. Where several of
# these match a path, the compiler takes the last.
RUSTFLAGS="--remap-path-prefix=$HOME=/home"
RUSTFLAGS="$RUSTFLAGS --remap-path-prefix=$PWD=/noot"
RUSTFLAGS="$RUSTFLAGS --remap-path-prefix=$target=/target"
RUSTFLAGS="$RUSTFLAGS --remap-path-prefix=$cargo_home/registry/src=/cargo"
export RUSTFLAGS

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# pack <system> <target of the compiler> <program>
pack() {
    cargo build --profile dist --target "$2" -p noottracker
    program=$target/$2/dist/$3
    for folder in "$HOME" "$PWD" "$target"; do
        if grep -q -a -F "$folder" "$program"; then
            echo "$program holds the name of a folder of this machine: $folder" >&2
            exit 1
        fi
    done
    name=noot-$1-x86_64
    mkdir "$work/$name"
    cp "$program" LICENSE NOTICE downloads/README.txt "$work/$name/"
    {
        echo "What is inside this program from others, and the licence of each."
        echo
        echo "The font Montserrat:"
        echo
        cat crates/noot-ui/fonts/OFL-Montserrat.txt
        echo
        echo "The font Inconsolata:"
        echo
        cat crates/noot-ui/fonts/OFL-Inconsolata.txt
        echo
        echo "The list of English words, made from the CMU Pronouncing Dictionary:"
        echo
        cat crates/noot-sung/data/LICENSE
        echo
        cargo metadata --format-version 1 --filter-platform "$2" | python3 -I downloads/third-party.py
    } > "$work/$name/THIRD-PARTY.txt"
    chmod 644 "$work/$name"/*
    chmod 755 "$work/$name/$3"
}

pack linux x86_64-unknown-linux-gnu noottracker
tar -C "$work" --sort=name --owner=0 --group=0 --numeric-owner -cf - noot-linux-x86_64 | xz -9e > downloads/noot-linux-x86_64.tar.xz

pack windows x86_64-pc-windows-gnu noottracker.exe
rm -f downloads/noot-windows-x86_64.zip
(cd "$work" && zip -q -r -9 -X - noot-windows-x86_64) > downloads/noot-windows-x86_64.zip

ls -l downloads/noot-linux-x86_64.tar.xz downloads/noot-windows-x86_64.zip
