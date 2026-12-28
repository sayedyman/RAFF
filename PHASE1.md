# Raff — Phase 1 (27 Dec 2026)

Fork of PdfCraft (MIT OR Apache-2.0, notices kept; see FORK.md), rebranded to Raff with a
library home screen. Work happens in `~/workspace/raff/`; `~/workspace/raff-study/` stays
pristine as the reference study/build.

## What changed

Rebrand:
- App name Raff: window title (`apps/pdfcraft/src/main.rs`, `crates/ui-egui/src/app.rs`
  sync_titles), `--version`/help, About dialog, Home welcome/privacy copy.
- ArtCraft mark/wordmarks removed from the UI; `brand.rs` and About now draw the Raff
  shelf mark (`assets/raff/raff-mark.svg`). Community/Discord card copy remains upstream's
  links; removing/replacing them is a later decision.
- Icon: clean geometric shelf icon generated from the symbol (black #131313 rounded
  square, off-white books, charcoal shelves, one tilted book) at 32–512px in
  `assets/raff/`; wired as window icon and update icon. Logo lockup in `assets/raff/`.
- Identity: app id `online.sayedportfolio.raff`, settings folder `Raff` (fresh settings;
  PdfCraft settings are not migrated).

Library (`crates/ui-egui/src/home/library_ui.rs`, section on Home above Recent):
- Choose one books folder (system picker); scanned recursively in the background for
  PDF + EPUB (caps: 2,000 books / 50,000 entries). Books stay in place, referenced.
- Cover grid: PDF first page rendered in the scan job, cached as a texture for the
  session; title/author/pages from PDF metadata, file-name fallback. EPUB listed with a
  placeholder; opening it shows a notice (reader is phase 2).
- Tags: multiple per book, edited as comma-separated text; filter by tag.
- Reading status per book: Up next / Reading / Finished (click to cycle); filter by
  status. A book with progress and no set status shows as Reading.
- Progress % for PDFs from the app's last-view records (page reached / page count),
  shown as a bar. It updates when a tab closes / settings save, not live while reading.
- Search by title/author. Click a cover to open the PDF in the existing viewer.
- Persistence: `library.json` (folder + tags + status per absolute path) in the app
  config folder. Covers/metadata are re-scanned each launch (no on-disk cover cache yet).

Files touched: `crates/ui-egui/src/home/library_ui.rs` (new), `home.rs`, `lib.rs`,
`app.rs`, `brand.rs`, `dialogs/about.rs`, `app/settings.rs`, `apps/pdfcraft/src/main.rs`,
`assets/raff/*`, `packaging/raff/*`, `FORK.md`, this file.

## Verification

- `cargo check -p pdfcraft-ui-egui` passes (one pre-existing unused-dependency warning).
- Unit tests for status cycling and library.json round-trip are in `library_ui.rs`;
  running the crate test suite was started but stopped for time (test compile is very
  large on this VM) — not yet run to completion.
- Binary smoke test passes: `raff --version` → `raff 0.23.1`, `--help` shows Raff usage.
- GUI visual verification: not done here (Xvfb run fails to open an X connection in this
  VM; libxkbcommon-x11 also missing, known from BUILD.md). First visual check is Sayed's
  run on Fedora.

## Test build for Fedora

Tarball `dist/raff-phase1-linux-x86_64.tar.gz` (89 MB; stripped debug binary 285 MB): binary `raff`, `.desktop`, icons,
`install.sh` / `uninstall.sh` (per-user install to ~/.local, nothing system-wide,
existing apps untouched; undo with uninstall.sh). Debug build, large; a stripped
release build is a later step. Runtime needs the usual desktop libs; if it fails to
start: `sudo dnf install libxkbcommon-x11 mesa-libGL vulkan-loader`.

To test: unpack, `./install.sh`, run `raff`, on Home choose your books folder, check
covers/tags/status/progress, open a book, close it, and confirm progress appears.
Report what looks wrong; screenshots help.

## Known limits / next

- EPUB reading + covers: phase 2. Conversion: phase 3. GNOME-native UI: deferred.
- Cover cache on disk, live progress while reading, rescan button, removing upstream
  community links, release/AppImage packaging, licence choice for publishing (GPL
  discussed) — later steps, Sayed decides.

## Upstream debrand audit (27 Dec 2026, after Sayed's screenshot)

Removed/disabled: auto-updater entirely (startup check, Help command, dialog, pending
update on exit; `platform/updates.rs` is now no-ops), Help menu links (Discord, web page,
GitHub, website), title-bar Discord button, Home community card, About community links and
"forked from" blurb line, Preferences update row, CLI Discord/web/source lines, legacy
ArtCraft profile path, ArtCraft Launcher agents-switch watching (Raff's own consent decides;
default agent folder now Documents/Raff/Agents), user-facing "PdfCraft" strings across UI/apps
swept to Raff (49 files), upstream assets deleted (assets/app-icon, assets/demo showcase,
docs/brand) with Windows icon repointed to assets/raff/raff.ico, upstream packaging deleted
(linux/macos/windows/freebsd/web/nightly scripts; only packaging/raff remains).

Kept, with justification: MIT/Apache license files, NOTICE, ATTRIBUTION, FORK.md fork
attribution, contributor credits in About (attribution), LegalCopyright string. Build-time
only (no runtime contact): storytold/craft-libs git dependencies, craft-i18n translation
catalogs baked in at build, egui fork. XFDF namespace URI is an identifier written into
exported files, never fetched. Remaining "ArtCraft" strings inside the binary come from the
craft-libs framework (agents-page wording variants and an env-var name); the launcher path
is no longer watched or reachable from Raff's own code. No telemetry/crash reporting found.

## UI redesign — Black Minimal (27 Dec 2026)
Direction 2 approved by Sayed. Home rebuilt: left sidebar (RAFF, Library/Reading/Finished/
Up next with counts, Tags, Tools, Settings), search + Add book top bar, Library title/count,
Continue reading row, cover grid cards (cover/title/author/tag+format chips/progress/status/
edit tags). PDF tools moved to Tools view (all catalog categories, pinned tools, pin tool/folder,
recent files, pinned folders, privacy note). Dark tokens set to DESIGN.md palette, shadows off.
AppImage rebuilt (87 MB). No visual verification in VM; Sayed checks on Fedora.
Known gaps vs mockup: no icons in nav (text only), no time-left estimate, craft chrome
(title bar/tabs) still framework-themed, light theme not yet restyled.
