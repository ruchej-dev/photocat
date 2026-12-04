# Packaging and releases

The program is one binary, and a release is one GitHub release with a package for every supported
system. There is no installer that writes outside the package manager, no service, no auto-update and
no background process: a package puts `photocat`, its desktop entry and its icons in place, and the
program keeps its database, previews, face crops and models in the user's cache.

## What a release publishes

A tag `vX.Y.Z` produces these files on the release page, with `SHA256SUMS.txt` beside them:

| File | System | How it is installed |
|---|---|---|
| `photocat_X.Y.Z_amd64.deb` | Ubuntu 24.04+, Debian 13+, Linux Mint 22+ (every apt system) | `sudo apt install ./photocat_X.Y.Z_amd64.deb` |
| `photocat-X.Y.Z-1-x86_64.pkg.tar.zst` | Arch Linux | `sudo pacman -U photocat-X.Y.Z-1-x86_64.pkg.tar.zst` |
| `photocat-X.Y.Z-linux-x86_64.tar.gz` | any distribution with glibc 2.39 or newer that is not packaged above | unpack and run `./photocat`; the manual is `./photocat.1` |
| `photocat-X.Y.Z-windows-x86_64.zip` | Windows 10/11, x86_64 | unpack anywhere, run `photocat.cmd` |
| `photocat-macos-X.Y.Z.dmg` | macOS 11+, Apple Silicon | open, drag `photocat.app` into Applications |
| `photocat-macos-X.Y.Z.tar.gz` | the same, without the disk image, plus the plain binary and the manual | unpack and run |

The `.deb` and the Arch package install the same tree:

    /usr/bin/photocat
    /usr/share/applications/photocat.desktop
    /usr/share/icons/hicolor/{16x16,32x32,48x48,64x64,128x128,256x256}/apps/photocat.png
    /usr/share/man/man1/photocat.1.gz  (the CLI manual; plain 1 in the Arch package)
    /usr/share/doc/photocat/           (copyright, NOTICE, changelog — the .deb)
    /usr/share/licenses/photocat/      (LICENSE, NOTICE — the Arch package)

After an install, `man photocat` prints the manual. The portable Linux and macOS archives carry the
same `photocat.1` next to the binary.

## How big the binary is

The release is one file of about 58 MiB, and the compressed artifacts follow it (0.3.0 shipped a
20 210 396 B `.deb`, a 26 988 829 B Arch package and a 29 377 926 B portable Linux folder from a
75 019 808 B binary). Almost none of it is our code: 1.7 MiB of symbols are the eight crates of the
workspace, and the rest is the code the program stands on — ONNX Runtime for CLIP and the faces, the
window with its renderer, the image and video decoders, SQLite, TLS (`docs/ARCHITECTURE.md` § "The
size of the binary").

`[profile.release]` is therefore part of the packaging: `lto = "fat"`, `codegen-units = 1` and
`strip = "symbols"` (ADR 0069) took 95 393 792 B — what a plain `cargo build --release` wrote on
2026-12-04 — down to 60 329 104 B from the same command, with the player's decode rate unchanged. The
`strip` in the Linux job and the `strip` option of the PKGBUILD are no-ops now, kept so that a build
made without the profile still ships a stripped file.

## What the program needs from the system

- **glibc 2.39 or newer** on Linux — that is Ubuntu 24.04, Debian 13, Linux Mint 22 and everything
  newer. A binary built against a newer glibc does not start on an older system, so the build image
  sets the floor, and the floor is not ours to choose: the prebuilt ONNX Runtime that `ort` links
  refers to `__isoc23_strtol` and `_M_replace_cold` — glibc 2.38 and GCC 13's libstdc++ — and a
  release built in `ubuntu:22.04` does not link at all (measured 2026-11-29). Ubuntu 22.04 and
  Debian 12 are therefore not supported yet; see the last section.
- **ALSA** (`libasound2`, `libasound2t64` on the 64-bit `time_t` systems, `alsa-lib` on Arch) for the
  sound of the built-in player.
- **libjpeg-turbo is inside the binary.** The `turbojpeg` crate needs 3.0 or newer (the DCT-scaled
  decode of the full-screen viewer) and no Ubuntu LTS has it — 22.04 ships 2.1.2, 24.04 ships 2.1.5.
  The release therefore links the pinned 3.2.1 statically (`packaging/linux/install-deps.sh`), and the
  `.deb` declares no `libturbojpeg` at all. The Arch package, built by `makepkg` from source, uses the
  distribution's own `turbojpeg`, which is 3.x there.
- **`ffmpeg`, `ffprobe` and `tesseract` are optional** and are never bundled (ADR 0023): without them
  photos work while video covers, the video player's fallback and text recognition are named as
  unavailable. `photocat doctor` says what is present.
- **The ML weights are not in the package** (218–393 MiB, and they change with the model, not with the
  code): the program downloads them itself, over HTTPS, after an explicit press in Settings
  (ADR 0047). Nothing is sent anywhere.

The `.deb` recommends the optional programs (`Recommends: ffmpeg, tesseract-ocr, tesseract-ocr-rus,
tesseract-ocr-eng`); `apt` installs them by default and the flags `--no-install-recommends` leaves
them out.

## How a release is made

A release opens with one command (`packaging/version.sh`, M38.1):

    packaging/version.sh check                 # does everything say the same number?
    packaging/version.sh release --push        # bump, commit "Release X.Y.Z", tag, push

`release` without a number picks the next version from the `[Unreleased]` section: `### Added`
means a minor release, anything else a patch (a major bump is always typed by hand:
`release 1.0.0`). It bumps `Cargo.toml` + `Cargo.lock`, turns `## [Unreleased]` in both changelogs
into `## [X.Y.Z] — DATE` with a new empty `[Unreleased]` above it, commits exactly those four files
and makes the annotated tag. The separate steps stay available as `bump [X.Y.Z|auto]`, `git commit`
and `tag`.

The bump moves the workspace `version` in `Cargo.toml` (the one source of the number, ADR 0068),
updates `Cargo.lock` through `cargo update --workspace`, and refuses an older or unchanged number,
a tag that already exists, and an empty `[Unreleased]` (nothing to release). `--dry-run` prints the
steps and writes nothing; `--date YYYY-MM-DD` names the release date instead of today. `check` is
the same comparison `check.sh` makes, and `tag` refuses a dirty tree (without `--push` it creates
the tag and prints the command). `--push` pushes the branch **and then** the tag, in that order, so
the tag never names a commit `origin` does not have — the release commit is on `main` when the
workflow of the tag starts (M38.1).

`.github/workflows/release.yml` then runs five jobs in parallel for that tag:

1. **Linux** — in an `ubuntu:24.04` container: `packaging/linux/install-deps.sh` installs the
   development packages and builds libjpeg-turbo 3.2.1 statically, `packaging/check.sh` renders the
   man page and checks the desktop entry and icons, then a release build, `strip`,
   `photocat --help`/`doctor` as a smoke test, then the `.deb` (`packaging/linux/make-deb.sh`) and
   the `.tar.gz`. The `.deb` is installed into the container and started once before it is published.
2. **Arch** — in an `archlinux:base-devel` container: `makepkg` over `packaging/arch/PKGBUILD` as a
   non-root builder, then the package is installed with `pacman -U`, started once and removed.
3. **Windows** — on `windows-2022` with the MSVC toolchain: the release build, then the portable
   folder — `photocat.exe`, `DirectML.dll` and the other DLLs the `ort` download leaves in
   `target\release`, the four VC++ runtime DLLs, the two launchers and the two readmes (ADR 0050).
4. **macOS** — on `macos-14`: `aarch64-apple-darwin`, then `packaging/macos/make-app.sh` builds
   `photocat.app` (Info.plist, the `.icns` from `assets/photocat-1024.png`, an ad-hoc signature), a
   `.dmg` and a `.tar.gz` with the bundle and the plain binary.
5. **Publish** — downloads every artifact, writes `SHA256SUMS.txt`, creates the GitHub release and
   attaches everything to it. A tag with `-alpha`, `-beta` or `-rc` in it is published as a
   pre-release.

`workflow_dispatch` builds the same artifacts without publishing anything (the Arch job is skipped:
it builds from the tag, and a manual run has none). That is how the pipeline itself is tested before
a real release.

When the release is published, a sixth job posts the announcement to the Telegram channel — the same
tag, the version and the release link, nothing else (see below).

The version comes from `Cargo.toml`, and a tag that disagrees with it stops the Linux job before
anything is built.

## Arch User Repository

The AUR entry is `photocat`: the package builds from the release tarball of the tag and verifies its
`sha256`, which is the form AUR expects. One-time setup:

1. an account at [aur.archlinux.org](https://aur.archlinux.org) — no approval is involved;
2. the SSH public key registered there: *My Account → SSH Public Key*.

Then a release is one command from the repository:

    packaging/arch/push-to-aur.sh 0.1.0            # writes PKGBUILD + .SRCINFO, commits, pushes
    packaging/arch/push-to-aur.sh 0.1.0 --dry-run  # the same without the push

It runs `release-pkgbuild.sh` (the tag's tarball, its `sha256`, the `.SRCINFO`), clones
`ssh://aur@aur.archlinux.org/photocat.git`, commits and pushes. `makepkg` is needed (Arch, or an
`archlinux:base-devel` container); the package itself is not built here — AUR builds it for the
person who installs it.

The PKGBUILD in the repository is the same file AUR carries, kept at the last release: change
`pkgver` and the checksum with `release-pkgbuild.sh`, and bump `pkgrel` by hand when only the
packaging changed.

AUR is fed by that command and not by CI on purpose: it needs the owner's SSH key, and a key that
lives in a CI secret can publish anything the key can reach. The release workflow still builds and
publishes the Arch package itself, from the same PKGBUILD.

## The channel post

The `Release` workflow posts one message to Telegram after the release:

- the text is `packaging/telegram/message.ru.md` (the English source of the same text is
  `message.md`); the workflow fills in `@VERSION@` and the four links — the release, the list of
  releases, the changelog and the project page;
- **the post names what changed.** `@WHATSNEW@` is `packaging/telegram/whatsnew.sh CHANGELOG.ru.md
  VERSION 6`: at most six bullets of the version's section of the changelog, at most two from one
  `###` group, each joined to one line and cut at its first colon or dash (the lead is the
  statement) or, with no such stop, at 200 bytes on a comma or a word with an `…`. The milestone tag,
  the backticks and the bold marks are dropped — a post, not the journal; the full list is one link
  away. A version whose section is missing stops the post instead of announcing "a new release" with
  nothing in it;
- **one post per release**: after a successful send the release body gets a hidden
  `<!-- photocat-announce -->` marker, and a run that finds it posts nothing. A re-run, a re-run
  after a fix and a manual run all read the same line, so a release cannot be announced twice;
- **the preview is the project site, not the release page.** Telegram builds a preview from the
  `og:image` of the page it fetches, and GitHub puts *its own generated card* there for a release
  (`opengraph.githubassets.com/…`), so a preview of `…/releases/tag/vX` can never be our 1280×640
  card. The job therefore sends `link_preview_options` naming `https://ruchej-dev.github.io/photocat/`,
  whose `og:image` is that card, served from the site itself (`docs/assets/photocat-social.png`,
  copied there by `assets/render.sh`). Telegram caches a preview per URL, so changing it means editing
  the message, not sending it again;
- `dry_run = true` with `announce` prints the message and stops — the way to check the wording and
  the marker without touching the channel;
- the marker also carries the message id (`<!-- photocat-announce: 137 -->`), so a run with
  `edit = true` *edits* that message — text and preview — instead of posting a second one. That is how
  the wording or the preview of an announcement that is already in the channel is fixed;
- the message is plain text — no Markdown parse mode, so no escaping can break it;
- `TELEGRAM_BOT_TOKEN` and `TELEGRAM_CHAT_ID` live in the repository's secrets (*Settings → Secrets
  and variables → Actions*). Without them the step prints one line and posts nothing, so a fork of
  the repository releases normally;
- the bot is created with [@BotFather](https://t.me/BotFather) (`/newbot`), added to the channel as
  an administrator, and the chat id is `@channelname` or the number `-100…`.

The post carries the version and the release link and nothing else: no paths, no counts, no
statistics of the archive (`AGENTS.md` §1 — nothing about the owner's archive leaves the machine).
If the secrets were added after a release, the post goes out with *Actions → Release → Run workflow*,
`announce` = `0.1.0`. Such a run builds nothing and publishes nothing — it only posts the message of
that version (every build job is skipped). To post it *again* on purpose — a corrected wording, a
deleted message — remove the marker from the release body first; that is the only thing the check
reads.

## Building a package by hand

Every recipe is in the repository and does not depend on GitHub.

**Linux (the same image and the same steps as CI):**

    bash packaging/check.sh                      # the desktop entry, the icons and the man page
    bash packaging/linux/build-in-docker.sh      # dist/*.deb and dist/*.tar.gz; needs docker

**Arch Linux:**

    cd packaging/arch && makepkg -si             # builds from the current tag, installs it

**Windows:** `cargo build --release`, then copy `photocat.exe`, the DLLs from `target\release`,
`msvcp140.dll`, `msvcp140_1.dll`, `vcruntime140.dll`, `vcruntime140_1.dll` (from
`C:\Windows\System32`), `packaging/windows/*.cmd` and the readmes into one folder. The exe itself
carries its mark and its `VERSIONINFO` from `crates/photocat/build.rs`: `assets/photocat.ico` (16 to
256 px, built by `assets/render.sh`) and the version from `Cargo.toml`, compiled by the MSVC resource
compiler through `embed-resource` — no committed script with a literal version (M34.6, ADR 0068).

**macOS (Apple Silicon):**

    cargo build --release --target aarch64-apple-darwin
    bash packaging/macos/make-app.sh target/aarch64-apple-darwin/release/photocat 0.1.0 dist

The first build on a machine downloads the ONNX Runtime binaries `ort` ships for the target
(`~/.cache/ort.pyke.io`, ~100 MiB, cached by CI as well). `Cargo.toml` takes `ort` with
`tls-rustls`, so no OpenSSL headers are needed anywhere; the program itself uses `rustls` for the
same reason (ADR 0047).

## Known limitations

- **The Windows download is unsigned**, so SmartScreen shows "Windows protected your PC" on the first
  start: *More info → Run anyway*. **The macOS bundle is not notarized**, so Gatekeeper refuses the
  first launch: right-click → *Open*, or `xattr -dr com.apple.quarantine /Applications/photocat.app`.
  Both need a paid certificate and a notarization step that is not done yet.
- **macOS is Apple Silicon only.** The prebuilt ONNX Runtime that `ort` links has no
  `x86_64-apple-darwin` build, so an Intel Mac would need ONNX Runtime compiled from source or the
  `load-dynamic` feature and a `libonnxruntime.dylib` installed by hand. Neither is done; an Intel
  build does not exist rather than existing and failing on the ML passes.
- **Alpine and other musl systems are not supported**: the release is linked against glibc.
- **Ubuntu 22.04 and Debian 12 do not work yet.** Their glibc (2.35 and 2.36) is older than what the
  prebuilt ONNX Runtime that `ort` links needs (2.38), and they ship libjpeg-turbo 2.x. The way out is
  measured, not guessed: Microsoft's own `libonnxruntime.so` 1.31.1 asks for `GLIBC_2.28` at most, so
  `ort`'s `load-dynamic` with that library in the package would run there — `plan/BACKLOG.md` § M28.2
  has the recipe and its price (a second package and the end of "one binary" on Linux).
- **No AppImage, Flatpak or Snap.** The `.deb` and the Arch package install into the system's own
  tree, and the `.tar.gz` is the fallback for the rest (ADR 0053).
- **The AUR has no entry yet.** `packaging/arch/PKGBUILD` is what one would submit; it takes the
  source through `git+https://…#tag=v$pkgver`, so a submitted copy would switch to the release
  tarball and `updpkgsums`.
- **The release is not hermetic**: `ort` fetches its ONNX Runtime build from the pyke CDN at compile
  time, so a build needs the network. That is the price of statically linking 58 MB of runtime.
