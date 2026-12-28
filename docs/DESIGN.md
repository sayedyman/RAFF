# Raff Design System — Direction 2: Black Minimal

Chosen by Sayed 27 Dec 2026 from three directions. Reference mockup:
~/workspace/imagine_media/media-generation-desktop-app-ui-mockup-ebook-li-0-5460b91a-2568-4caa-8354-a4b1028a6206.webp

## Principles
- Library is the product. Tools are secondary.
- Book covers are the only color. UI stays black/charcoal/off-white.
- One accent color, used sparingly (progress, selection, primary action).
- No shadows. Separation by background steps and 1px borders.
- Generous whitespace; dense tool grids leave the home screen.

## Color tokens (dark, default)
- bg: #0E0E0E (app background)
- surface: #161616 (sidebar, panels)
- card: #1C1C1C (book cards, continue-reading cards)
- card-hover: #222222
- border: #2A2A2A (1px)
- text: #F2F2F0 (primary)
- text-muted: #9A9A96 (secondary: author, meta)
- accent: #C6F24E (lime, from mockup) — progress bars, selected nav, primary button
- accent-text: #131313 (text on accent)
- danger: #E5484D

Light theme later: invert steps (bg #F8F8F6, surface #FFFFFF, card #FFFFFF,
border #E4E4E0, text #131313, same accent darkened for contrast #7BA428).

## Typography
- UI font: Inter (fallback system sans). Arabic: IBM Plex Sans Arabic.
- Display (Library title): 28px semibold
- Section (Continue reading): 17px semibold
- Book title: 14px medium, 2 lines max
- Meta/author: 12px muted
- Nav item: 14px; counts 12px muted, accent when selected
- Tag chip: 11px

## Spacing / radius
- Base unit 4px. Page padding 32px. Card gap 20px. Sidebar width 240px.
- Radius: cards 12px, buttons/chips 8px, covers 6px, inputs 10px.
- Cover aspect 2:3, centered in card with 16px padding.

## Layout (home)
- Left sidebar: RAFF wordmark, Library / Reading / Finished / Up next with
  counts, Tags section (UX, UI, Novels...), Collections later, Settings bottom.
- Top bar: search centered, Add book primary button right.
- Main: "Library" title + book count, Continue reading row (progress %,
  pages, time left), Recently added cover grid.
- PDF tools move out of home into a Tools section (sidebar or top-level tab):
  Edit, Organize, Convert, Protect, etc. grouped, not 30 tiles on home.

## Components
- Book card: cover, title, author, tag chip + format chip (PDF/EPUB),
  progress bar + "Page X of Y" when started.
- Continue card: small cover, title, author + tag, progress bar, %, time left.
- Nav item: icon, label, count; selected = card bg + accent count.
- Chips: muted bg #242424, muted text; selected = accent bg.
- Buttons: primary accent; secondary card bg + border.
- Search: surface bg, border, muted placeholder, shortcut hint.

## Implementation notes (egui)
- Theme via egui Visuals + custom fonts; no GTK rewrite (deferred).
- Sidebar + main as panels; cover grid via existing library_ui.
- Keep all existing tools reachable under Tools.

## Stitch update (28 Dec 2026, supersedes tokens above)
Source: Google Stitch project projects/17550516078442366164, full extract in STITCH-DESIGN.md.
- bg #0E100C, surface-low #171A14, card #1C1F18, card-high #252920, outline-variant #363B2E
- text #E8EAE2, muted #A9AFA0, accent #B8EA27, on-accent #151F00, primary-container #273500
- Radius 8 buttons/inputs/nav, 12 cards/panels, 6 chips/covers; spacing 4/8 grid, page margin 24, gutters 16/24, section 40, sidebar 240
- Fonts: Albert Sans headlines/nav, Commissioner body, Source Code Pro mono
- Change folder: Settings > Library Folder tab only, never Home or General tab

## Approved color system (28 Dec 2026)
Dark: bg #0D0D0D, sidebar #101010, cards #171717, elevated #1E1E1E, hover #252525, text #F0EEE8, secondary #A09F98, muted #6F6F69, border #292929, olive #87966A, terracotta #C08060.
Light: bg #F4F2EC, sidebar #EEECE5, cards #FFFEFA, elevated #FFFFFF, hover #E9E6DC, text #252720, secondary #77776F, muted #99978F, border #DEDCD3, olive #65734F, terracotta #B87554.
Only Appearance Mode Light/Dark/System with these fixed palettes; no themes.
