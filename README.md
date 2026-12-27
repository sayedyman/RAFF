<p align="center">
  <img src="assets/raff/raff-logo.png" alt="Raff" width="520">
</p>

# Raff — رَفّ

**Your books, on one shelf.** Raff is a personal ebook library and PDF
reader/editor for Linux: point it at one folder of books and it shows them as a
cover grid you can organize with tags, reading status and progress, on top of a
full PDF workbench.

Raff is a fork of [PdfCraft](https://github.com/storytold/pdfcraft) by
storytold, used under its MIT OR Apache-2.0 licence. The library, branding and
roadmap are by [Sayed Elghanam](https://sayedportfolio.online).

> Status: early. Phase 1 is out for testing. EPUB books appear in the library;
> reading them inside Raff is the next phase.

## Features

### Library (new in Raff)

- **One folder, whole library.** Choose your books folder once; Raff scans it
  recursively and shows every book as a cover. Books stay where they are,
  Raff only references them.
- **Cover grid.** PDF covers are rendered from the first page, with title,
  author and page count from the book's metadata.
- **Tags.** Give each book as many tags as you like (UX, UI, novels, ...)
  and filter the shelf by tag.
- **Reading status.** Mark books as *Up next*, *Reading* or *Finished* and
  filter by status.
- **Progress.** See how far you got in each PDF as a percentage bar, and pick
  up where you left off.
- **Search** by title or author.

### PDF workbench (from PdfCraft)

- Read, organize, combine and split PDFs: reorder or delete pages like cards,
  merge files, extract pages.
- Edit and annotate: comments, highlights, form filling, signing.
- Protect: passwords and permissions, redaction of sensitive text.
- OCR for scanned documents, export, print, compare versions, and more.
- Everything runs locally. No account, no cloud, no telemetry.

## Install

### AppImage (recommended, Linux x86_64)

1. Download `Raff-x86_64.AppImage` from the
   [latest release](https://github.com/sayedyman/RAFF/releases).
2. Make it executable:

   ```bash
   chmod +x Raff-x86_64.AppImage
   ```

3. Double-click it, or run `./Raff-x86_64.AppImage`. No installation needed;
   deleting the file removes Raff.

On Fedora, if Raff does not start, install the runtime libraries once:

```bash
sudo dnf install libxkbcommon-x11 mesa-libGL vulkan-loader
```

### Build from source

You need Rust 1.95 or newer (via [rustup](https://rustup.rs)) and several GB
of free disk for the first build.

```bash
git clone https://github.com/sayedyman/RAFF.git
cd RAFF
cargo build -p pdfcraft --release
./target/release/raff
```

## Roadmap

- [x] **Phase 1 — Library.** Raff identity, books folder, cover grid, tags,
  reading status, progress, search and filters.
- [ ] **Phase 2 — EPUB reader.** Open EPUB books inside Raff: chapters,
  text and images, remembered reading position.
- [ ] **Phase 3 — Conversion.** Convert EPUB to PDF (and more formats later).
- [ ] **Later.** Highlights and notes in the EPUB reader, page-to-image and
  text extraction, GNOME-native interface, more install formats.

## Licence and attribution

Raff is a fork of [PdfCraft](https://github.com/storytold/pdfcraft), copyright
its respective authors, used under the MIT OR Apache-2.0 licence. The original
licence notices (`LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`, `ATTRIBUTION.md`)
are kept unchanged in this repository.

Raff's additions (library, identity, roadmap) are by Sayed Elghanam. The Raff
name, shelf symbol and logo are his; please do not use them for your own fork.
You are welcome to use and modify the code under the licence terms, with
attribution to the original project and to Raff.
