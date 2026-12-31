<p align="center">
  <img src="assets/raff/raff-icon-256.png" width="128" height="128" alt="Raff icon">
</p>

<h1 align="center">Raff — رَفّ</h1>

<p align="center"><b>Your Books. Your Space.</b></p>

<p align="center">
  A personal ebook library and PDF reader/editor for Linux, with an Android phone version.<br>
  One folder of books as a cover grid, with tags, favorites, reading status,
  and progress that resumes where you left off.
</p>

<p align="center">
  <a href="https://github.com/sayedyman/RAFF/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/sayedyman/RAFF?style=flat&label=release&color=blue"></a>
  <a href="https://github.com/sayedyman/RAFF/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/sayedyman/RAFF/ci.yml?style=flat&label=CI"></a>
  <a href="LICENSE-MIT"><img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue?style=flat"></a>
  <a href="https://sayedportfolio.online"><img alt="Website online" src="https://img.shields.io/website?url=https%3A%2F%2Fsayedportfolio.online&style=flat&label=website&up_message=online&up_color=blue"></a>
  <a href="https://raw.githubusercontent.com/sayedyman/RAFF/main/android/raff-android.apk"><img alt="Android APK" src="https://img.shields.io/badge/Android-APK-3DDC84?style=flat&logo=android&logoColor=white"></a>
  <img alt="Platform: Linux (Fedora)" src="https://img.shields.io/badge/platform-Linux%20%7C%20Fedora-51A2DA?style=flat&logo=fedora&logoColor=white">
  <img alt="Written in Rust" src="https://img.shields.io/badge/Rust-DEA584?style=flat&logo=rust&logoColor=black">
</p>

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/sayedyman/RAFF/main/install.sh | sh
```

This installs the latest AppImage to `~/Applications`, adds a `raff` command,
and puts Raff in your app grid.

## Android (phone version)

**[Download the APK](https://raw.githubusercontent.com/sayedyman/RAFF/main/android/raff-android.apk)**
(Android 8+, no ads, works offline). Open it on your phone and allow
installing from this source if asked.

The same Raff on your phone: library with Continue Reading, Recently Read
and All Books, a books folder you choose, PDF and EPUB reading in Arabic
(RTL) and English with bookmarks, notes and search, and convert/edit tools
inside the open book. It checks for new versions on launch and from
Settings, About, and tells you when an update is available.

Source and details: [`android/`](android/).

## Update

```sh
raff --update
```

Or re-run the install command as a fallback:

```sh
curl -fsSL https://raw.githubusercontent.com/sayedyman/RAFF/main/install.sh | sh
```

Both check the installed version first: if Raff is already up to date they
say so and download nothing, and if a newer release is available they ask
before downloading it (`raff --update --yes` confirms up front). An update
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

- **Library home** — point Raff at one folder of books; it reads them in place
  (nothing is copied or moved) and shows them as a cover grid.
- **Continue Reading** — the last book you opened, front and center, with
  Recently Read and All Books below it.
- **Tags, favorites, status** — organize with multiple tags per book, a
  one-click favorite, and Reading / Finished / Up next status.
- **Progress that resumes** — every book remembers its page.
- **Full PDF tools** — annotate, highlight, fill and sign, organize pages,
  merge and split, OCR, protect, redact, compress, and more.
- **Highlights & notes export** — export a book's highlights and notes as a
  Markdown file for Obsidian or any editor.
- **Arabic and English** — full interface in both, with right-to-left layout
  in Arabic.
- **Light and dark** — warm paper light mode and a true-black dark mode with
  an olive accent.
- **Private by design** — works offline, no account, no telemetry. Raff only
  checks GitHub once a day for a newer release (you can turn that off).

## Download

Grab `Raff-x86_64.AppImage` from the
[latest release](https://github.com/sayedyman/RAFF/releases/latest), make it
executable, and run it:

```sh
chmod +x Raff-x86_64.AppImage
./Raff-x86_64.AppImage
```

## Roadmap

Raff is being built in phases. Done so far: the library home, tags, favorites,
status and progress, the Raff design system, Arabic/English with full RTL, and
the PDF reader/editor tools.

Next, in order:

1. **EPUB reader** — open EPUB books inside Raff with chapters, reading
   settings (font size, theme, spacing), position memory, and Arabic/RTL support.
2. **EPUB to PDF conversion.**
3. **Build four Coming soon tools** — Spreadsheet (.xlsx) export, Make
   accessible, Fix reading order, and the JavaScript Console.
4. **Remove the other sixteen Coming soon placeholders** that do not serve a
   personal library and reader (Preflight, PDF/X, PDF/UA, Output preview,
   Geospatial location, Timestamp, Encrypt with certificate, Page transitions,
   Cloud comment shape, Stamp comment, Archive documents, Manage embedded
   index, Document JavaScripts, Document actions, PostScript/EPS).
5. **Publish polish** — packaging, install/update flow, documentation,
   security and contribution files, and release quality.
6. **A website / portfolio page for Raff**, at the very end.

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
