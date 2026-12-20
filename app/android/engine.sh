#!/bin/sh
# SPDX-License-Identifier: MIT OR Apache-2.0
# The VOACAP engine the app predicts HF bands with (choosing a gateway, design §11.2), for an
# arm64 phone. Two parts:
#   app/src/main/jniLibs/arm64-v8a/libvoacapl.so   voacapl, cross-built here, linked statically.
#       Android installs a library's folder executable, so the program travels as a "library"
#       and the app runs it from there.
#   app/src/main/assets/engine/                      the itshfbc data tree (tgz) and the
#       notices that travel with the engine, from hf-predict's pinned Linux engine
#       (tools/engine/fetch.py checks its SHA-256): the data files are the same on every
#       little-endian machine.
# Skips what is already there. Needs git, gfortran-aarch64-linux-gnu, binutils-aarch64-linux-gnu,
# autoconf, automake, make and python3.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work="${WORK:-$here/build/engine}"
lib="$here/app/src/main/jniLibs/arm64-v8a/libvoacapl.so"
assets="$here/app/src/main/assets/engine"
tag="${VOACAPL_TAG:-v0.7.7}"
mkdir -p "$work"

if [ ! -s "$lib" ]; then
    src="$work/voacapl"
    if [ ! -d "$src/.git" ]; then
        git -c core.autocrlf=false clone --quiet --depth 1 --branch "$tag" \
            https://github.com/jawatson/voacapl "$src"
    fi
    cd "$src"
    # hf-predict's build leaves out the GPL-3 dst utilities the same way; the engine does
    # not use them
    sed -i.bak '/voacapl\/itshfbc\/bin\/dst\/Makefile/d' configure.ac
    sed -i.bak \
        -e 's|\(voacapl/itshfbc/bin/anttyp99\) *\\$|\1|' \
        -e '/^[[:space:]]*voacapl\/itshfbc\/bin\/dst$/d' \
        Makefile.am
    autoreconf -fi
    ./configure --host=aarch64-linux-gnu FC=aarch64-linux-gnu-gfortran \
        F77=aarch64-linux-gnu-gfortran CC=aarch64-linux-gnu-gcc
    make LDFLAGS="-static"
    mkdir -p "$(dirname "$lib")"
    aarch64-linux-gnu-strip -o "$lib" src/voacapw/voacapl
    cd "$here"
fi

if [ ! -s "$assets/itshfbc.tgz" ]; then
    rm -rf "$work/linux-x64"
    python3 "$root/tools/engine/fetch.py" get linux-x64 "$work/linux-x64"
    mkdir -p "$assets"
    tar -czf "$assets/itshfbc.tgz" -C "$work/linux-x64" itshfbc
    cp "$work/linux-x64/LICENSE-voacapl.txt" "$work/linux-x64/AUTHORS-voacapl.txt" \
        "$work/linux-x64/NOTICE-NTIA.txt" "$assets/"
fi
ls -l "$lib" "$assets"
