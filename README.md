<p align="center">
  <img src="assets/raff/raff-icon-256.png" width="128" height="128" alt="Raff icon">
</p>

<h1 align="center">Raff — رَفّ</h1>

<p align="center"><b>Your Books. Your Space.</b></p>

<p align="center">
  A personal ebook library and PDF reader/editor for Linux and Android.<br>
  One folder of books as a cover grid, with tags, favorites, reading status,
  and progress that resumes where you left off.
</p>

<p align="center">
  <a href="https://github.com/sayedyman/RAFF/releases/latest"><img alt="Latest desktop release" src="https://img.shields.io/github/v/release/sayedyman/RAFF?style=flat&label=desktop&color=blue"></a>
  <a href="https://github.com/sayedyman/RAFF/releases/tag/android-v0.3.13"><img alt="Latest Android release" src="https://img.shields.io/badge/android-v0.3.13-3DDC84?style=flat&logo=android&logoColor=white"></a>
  <a href="https://github.com/sayedyman/RAFF/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/sayedyman/RAFF/ci.yml?style=flat&label=CI"></a>
  <a href="LICENSE-MIT"><img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue?style=flat"></a>
  <a href="https://sayedportfolio.online"><img alt="Website online" src="https://img.shields.io/website?url=https%3A%2F%2Fsayedportfolio.online&style=flat&label=website&up_message=online&up_color=blue"></a>
  <img alt="Platform: Linux (Fedora) and Android" src="https://img.shields.io/badge/platform-Linux%20%7C%20Fedora%20%7C%20Android-51A2DA?style=flat&logo=fedora&logoColor=white">
  <img alt="Written in Rust" src="https://img.shields.io/badge/Rust-DEA584?style=flat&logo=rust&logoColor=black">
</p>

<p align="center">
  <b>Current versions:</b> Desktop (Linux) <b>0.26.10</b> · Android <b>0.3.13</b>
</p>

## Install (desktop, Linux / Fedora)

```sh
curl -fsSL https://raw.githubusercontent.com/sayedyman/RAFF/main/install.sh | sh
```

This installs the latest AppImage to `~/Applications`, adds a `raff` command,
and puts Raff in your app grid.

## Download

### Desktop (Linux / Fedora) — 0.26.10

Grab **`Raff-x86_64.AppImage` only** from the
[latest desktop release (v0.26.10)](https://github.com/sayedyman/RAFF/releases/tag/v0.26.10),
make it executable, and run it:

```sh
chmod +x Raff-x86_64.AppImage
./Raff-x86_64.AppImage
```

The other files in the release (`.bsdiff` delta files and `.sha256`
checksums) are used by Raff's updater for small delta updates and
verification — you don't need to download them.

### Android (phone) — 0.3.13

Download `raff-android.apk` from the
[latest Android release (android-v0.3.13)](https://github.com/sayedyman/RAFF/releases/tag/android-v0.3.13)
and install it. Updates after that arrive inside the app as small delta
downloads. The phone version is the desktop app adapted to the phone:
library, reading, and tools included, with text reflow for comfortable
reading on a small screen.

## Update

```sh
raff --update
```

Or re-run the install command as a fallback:

```sh
curl -fsSL https://raw.githubusercontent.com/sayedyman/RAFF/main/install.sh | sh
```

Updates are delta downloads: Raff fetches only the changed part, not the
whole app again, on both desktop and phone. Both commands check the
installed version first: if Raff is already up to date they say so and
download nothing, and if a newer release is available they ask before
downloading it (`raff --update --yes` confirms up front). An update
replaces Raff in place, keeping your library and settings.
You can also download the AppImage directly from
[Releases](https://github.com/sayedyman/RAFF/releases).

## Uninstall

```sh
raff --uninstall
```

This removes the AppImage, the `raff` command, the desktop entry and the
icons. Your books, library and settings are kept.

## Screenshots

<p align="center">
  <img src="docs/images/raff-home.png" width="49%" alt="Raff library home">
  <img src="docs/images/raff-home-arabic.png" width="49%" alt="Raff in Arabic, right-to-left">
</p>

## What Raff does

### Library and reading

- **Library home** — point Raff at one folder of books; it reads them in place
  (nothing is copied or moved) and shows them as a cover grid.
- **Continue Reading** — the last book you opened, front and center, with
  Recently Read and All Books below it.
- **Tags, favorites, status** — organize with multiple tags per book, a
  one-click favorite, and Reading / Finished / Up next status.
- **Progress that resumes** — every book remembers its page.
- **Many formats** — read PDF, EPUB, CBZ, MOBI and TXT books in the same
  library.
- **Focus mode** — hide the bars and panels so the page is the hero, with a
  visible exit button or Esc.
- **Offline dictionary** — tap a word to see its meaning from a local
  dictionary, no internet needed.
- **Read aloud (TTS)** — listen to your book with your device's own voices.
- **Search all books** — search the text of every book in your library at
  once, not just the one you have open.
- **Local reading stats** — your reading activity, kept on your device only.
- **Phone reflow** — on Android, text reflows to fit the small screen
  instead of forcing you to pinch and pan.

### PDF tools

- **Full PDF tools** — annotate, highlight, fill and sign, organize pages,
  merge and split, OCR, redact, compress, and more.
- **Extract pages as images** — pick pages or type a range like `1-3, 5`
  and each page comes out as its own image (PNG/JPEG/TIFF on desktop, a ZIP
  of JPEGs on the phone).
- **Grouped image tool** — the image tools live in one place with clear
  choices, including exporting the images embedded in a file.
- **Tools search** — a prominent search in the Tools page itself, so you
  find the tool by name instead of hunting through menus.
- **Protect + certificate signature** — set title/author and an owner
  password for edit protection, and sign with a digital certificate, all
  inside the Protect tool.
- **Highlights & notes export** — export a book's highlights and notes as a
  Markdown file for Obsidian or any editor.

### Everywhere

- **Arabic and English** — full interface in both, with right-to-left layout
  in Arabic.
- **Light and dark** — warm paper light mode and a true-black dark mode with
  an olive accent.
- **Delta updates** — updates download only the changed part, on desktop
  and phone alike; no silent full re-download.
- **Private by design** — works offline, no account, no telemetry, no usage
  tracking. Raff only checks GitHub once a day for a newer release (you can
  turn that off).

## Roadmap

Done so far: the library home with tags, favorites, status and progress;
PDF, EPUB, CBZ, MOBI and TXT reading; the full PDF toolset; Arabic/English
with full RTL; the Android version; focus mode, offline dictionary, read
aloud, all-books search and local reading stats; and delta updates on both
platforms.

Next:

1. **Windows and Ubuntu builds.**
2. **Publish polish** — packaging, install/update flow, documentation,
   security and contribution files, and release quality.
3. **A website / portfolio page for Raff**, at the very end.

## Build from source

```sh
git clone https://github.com/sayedyman/RAFF.git
cd RAFF
cargo build --profile raff -p pdfcraft
./target/raff/pdfcraft
```

## Documentation

- [Information architecture](docs/IA-COMPLETE.md)
- [Design system](docs/DESIGN.md)
- [Development](docs/development.md)
- [Architecture](docs/architecture.md)
- [Fork notes](docs/FORK.md)

## About

Raff is made by [Sayed Elghanam](https://sayedportfolio.online).
It is a fork of [PdfCraft](https://github.com/storytold/pdfcraft), an
open-source PDF reader and editor written in Rust; the original contributors
are credited in [docs/contributors.md](docs/contributors.md), and the fork
relationship is documented in [docs/FORK.md](docs/FORK.md).

## License

MIT OR Apache-2.0, same as PdfCraft. See [LICENSE-MIT](LICENSE-MIT) and
[LICENSE-APACHE](LICENSE-APACHE).
