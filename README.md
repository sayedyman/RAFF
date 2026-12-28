<p align="center">
  <img src="assets/raff/raff-icon-256.png" width="128" height="128" alt="Raff icon">
</p>

<h1 align="center">Raff — رَفّ</h1>

<p align="center"><b>Your Books. Your Space.</b></p>

<p align="center">
  A personal ebook library and PDF reader/editor for Linux.<br>
  One folder of books as a cover grid, with tags, favorites, reading status,
  and progress that resumes where you left off.
</p>

<p align="center">
  <a href="https://github.com/sayedyman/RAFF/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/sayedyman/RAFF?style=flat-square&color=65734F"></a>
  <a href="https://github.com/sayedyman/RAFF/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/sayedyman/RAFF/actions/workflows/ci.yml/badge.svg"></a>
  <img alt="Platform: Linux" src="https://img.shields.io/badge/platform-Linux-65734F?style=flat-square">
  <img alt="Written in Rust" src="https://img.shields.io/badge/written%20in-Rust-65734F?style=flat-square">
  <img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-65734F?style=flat-square">
  <img alt="No account, no telemetry" src="https://img.shields.io/badge/no%20account-no%20telemetry-65734F?style=flat-square">
</p>

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/sayedyman/RAFF/main/install.sh | sh
```

This installs the latest AppImage to `~/Applications`, adds a `raff` command,
and puts Raff in your app grid. Re-running it updates in place.
You can also download the AppImage directly from
[Releases](https://github.com/sayedyman/RAFF/releases).

## Screenshots

![Raff library home](docs/images/raff-home.png)

![Raff in Arabic, right-to-left](docs/images/raff-home-arabic.png)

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

## Build from source

```sh
git clone https://github.com/sayedyman/RAFF.git
cd RAFF
cargo build --profile raff -p pdfcraft
./target/raff/pdfcraft
```

## Documentation

- [Information architecture](IA-COMPLETE.md)
- [Design system](DESIGN.md)
- [Development](docs/development.md)
- [Architecture](docs/architecture.md)
- [Fork notes](FORK.md)

## About

Raff is made by [Sayed Elghanam](https://sayedportfolio.online).
It is a fork of [PdfCraft](https://github.com/storytold/pdfcraft), an
open-source PDF reader and editor written in Rust; the original contributors
are credited in [docs/contributors.md](docs/contributors.md), and the fork
relationship is documented in [FORK.md](FORK.md).

## License

MIT OR Apache-2.0, same as PdfCraft. See [LICENSE-MIT](LICENSE-MIT) and
[LICENSE-APACHE](LICENSE-APACHE).
