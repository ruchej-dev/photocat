photocat — a local-first catalog for a family photo archive
==========================================================

`photocat` is the whole program: no installer, no service, nothing to configure first. It keeps its
database, previews, face crops and models in `~/.cache/photocat` (or `$XDG_CACHE_HOME/photocat`),
never in the archive: no file is renamed, moved or deleted.

It needs **glibc 2.39 or newer** (Ubuntu 24.04, Debian 13, Linux Mint 22 and newer) and ALSA, which
every desktop distribution already has:

    Ubuntu / Debian / Mint   sudo apt install libasound2t64        (libasound2 before 24.04)
    Arch Linux               sudo pacman -S alsa-lib
    Fedora                   sudo dnf install alsa-lib

libjpeg-turbo is compiled into this binary, so nothing else is missing.

Then run it:

    ./photocat              # the window
    ./photocat index ~/Pictures
    ./photocat doctor       # what is present: ffmpeg, tesseract, the model

The manual of the commands is next to the binary: `man ./photocat.1`.

`ffmpeg`/`ffprobe` and `tesseract` are optional: they add video covers and text recognition, and the
program says which part is unavailable without them. The ML weights (tags, semantic search, faces)
are downloaded by the program itself from Settings, with a press and a progress row — nothing is
sent anywhere.

A `.deb` for the apt-based systems and an Arch package are published with every release; this folder
is for the rest. License: Apache 2.0 (LICENSE, NOTICE).
The project: https://github.com/ruchej-dev/photocat
