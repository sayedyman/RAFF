# RAFF — Stitch Design System (extracted 28 Dec 2026)

---
name: "RAFF Dark Studio"
description: "A crisp, dark-first desktop reading and library system pairing deep charcoal-olive surfaces with high-contrast lime-green accents."
---

## Overview

RAFF is a focused desktop PDF and book library application designed for long reading sessions and effortless collection management. The interface uses a dark-first, low-glare studio aesthetic: deep neutral-charcoal surfaces prevent eye strain, while electric lime-green accents clearly mark active reading states, primary actions, and focused navigation without visual noise.

## Colors

The palette pairs deep, low-glare charcoal-olive neutrals with RAFF's signature electric lime primary (`#B8EA27`). Surface tiers step outward cleanly from the base canvas (`surface-container-lowest`) to elevated cards (`surface-container-low`, `surface-container`, `surface-container-high`) so hierarchy is clear without heavy borders.

- **Primary (`#B8EA27`):** Reserved for primary calls to action (`+ Import Books`, `Continue`, `Change folder`), active view toggles, and reading progress indicators. Always paired with `on-primary` (`#151F00`) for crisp legibility.
- **Primary Container (`#273500`):** Used for active navigation items, selected segmented controls, and subtle lime-tinted highlights, paired with `on-primary-container` (`#D9FF79`).
- **Surfaces & Outlines:** Deep charcoal-olive tones (`#0E100C` to `#2F3428`) paired with subtle `outline-variant` (`#363B2E`) hairline borders. Pure `#000000` is avoided to prevent text halation.

```yaml
colors:
  primary: "#B8EA27"
  on-primary: "#151F00"
  primary-container: "#273500"
  on-primary-container: "#D9FF79"
  secondary: "#B6D171"
  on-secondary: "#151F00"
  secondary-container: "#2E3A14"
  on-secondary-container: "#D1EE8A"
  tertiary: "#BEC5EC"
  on-tertiary: "#121A38"
  tertiary-container: "#272F4E"
  on-tertiary-container: "#DDE1FF"
  error: "#FFB4AB"
  on-error: "#690005"
  error-container: "#93000A"
  on-error-container: "#FFDAD6"
  background: "#0E100C"
  on-background: "#E8EAE2"
  surface: "#12140F"
  surface-dim: "#0E100C"
  surface-bright: "#2F3428"
  surface-container-lowest: "#0A0C08"
  surface-container-low: "#171A14"
  surface-container: "#1C1F18"
  surface-container-high: "#252920"
  surface-container-highest: "#2F3428"
  on-surface: "#E8EAE2"
  surface-variant: "#363B2E"
  on-surface-variant: "#A9AFA0"
  outline: "#7E8474"
  outline-variant: "#363B2E"
  inverse-surface: "#E8EAE2"
  inverse-on-surface: "#1A1D11"
  inverse-primary: "#4E6700"
```

## Typography

**Albert Sans** gives headlines and navigation items a clean, geometric desktop presence, while **Commissioner** handles dense book metadata, settings descriptions, and UI labels with high legibility. **Source Code Pro** is used for file paths, page numbers, and keyboard shortcuts (`Ctrl+K`).

```yaml
typography:
  display-lg:
    fontFamily: "Albert Sans"
    fontSize: 36px
    fontWeight: 700
    lineHeight: 42px
    letterSpacing: -0.5px
  display-lg-mobile:
    fontFamily: "Albert Sans"
    fontSize: 28px
    fontWeight: 700
    lineHeight: 34px
    letterSpacing: -0.25px
  headline-lg:
    fontFamily: "Albert Sans"
    fontSize: 24px
    fontWeight: 600
    lineHeight: 30px
    letterSpacing: -0.25px
  headline-md:
    fontFamily: "Albert Sans"
    fontSize: 18px
    fontWeight: 600
    lineHeight: 24px
    letterSpacing: -0.1px
  title-md:
    fontFamily: "Albert Sans"
    fontSize: 15px
    fontWeight: 600
    lineHeight: 20px
    letterSpacing: 0px
  body-md:
    fontFamily: "Commissioner"
    fontSize: 14px
    fontWeight: 400
    lineHeight: 20px
    letterSpacing: 0px
  body-sm:
    fontFamily: "Commissioner"
    fontSize: 12px
    fontWeight: 400
    lineHeight: 16px
    letterSpacing: 0.1px
  label-lg:
    fontFamily: "Commissioner"
    fontSize: 13px
    fontWeight: 500
    lineHeight: 18px
    letterSpacing: 0.1px
  label-sm:
    fontFamily: "Commissioner"
    fontSize: 12px
    fontWeight: 600
    lineHeight: 14px
    letterSpacing: 0.5px
  mono-sm:
    fontFamily: "Source Code Pro"
    fontSize: 12px
    fontWeight: 500
    lineHeight: 16px
    letterSpacing: 0px
```

## Layout & Spacing

The desktop shell uses a fixed `240px` left navigation sidebar paired with a fluid main workspace (`1280px+` desktop viewport). Book grids use a responsive 4-column CSS Grid with consistent `16px` (`gutter-md`) or `24px` (`gutter-lg`) gaps. Every spacing step adheres to a strict `4px` / `8px` grid so cards, toolbars, and form rows align cleanly.

```yaml
spacing:
  gutter-xs: 4px
  gutter-sm: 8px
  gutter-md: 16px
  gutter-lg: 24px
  gutter-xl: 32px
  section: 40px
  page-margin: 24px
```

## Elevation & Depth

Hierarchy relies on **tonal layering** and **low-contrast hairline outlines** (`1px solid outline-variant`) rather than heavy drop shadows. The app chrome (`surface-container-lowest` top bar and `surface-container-low` sidebar) recedes behind the main content canvas (`surface`), while interactive cards (`surface-container`) lift slightly on hover (`surface-container-high`).

## Shapes

A crisp, modern desktop radius scale: `8px` (`DEFAULT`) for buttons, inputs, and sidebar items, `12px` (`md`) for book cards and settings panels, and `6px` (`sm`) for small badges, tags, and segmented control pills.

```yaml
rounded:
  sm: 6px
  DEFAULT: 8px
  md: 12px
  lg: 16px
  xl: 24px
  full: 9999px
```

## Motion & Micro-interaction

Interactions are immediate and restrained. Hover and focus transitions resolve in `100ms` so desktop controls feel responsive without distracting from reading.

```yaml
motion:
  state-change:
    duration: 100ms
    delay: 0ms
    timingFunction: ease-out
  surface-enter:
    duration: 180ms
    delay: 0ms
    timingFunction: cubic-bezier(0.2, 0, 0, 1)
```

## Voice & Content Strategy

- **Tone:** Concise, calm, and utility-driven. Avoid marketing fluff or celebratory filler.
- **Capitalisation:** Sentence case for headings, settings labels, and tooltips; concise verb-first labels for primary actions (`Continue`, `Import Books`, `Change folder`).
- **Numbers:** Use `tabular-nums` for page counts, reading percentages, zoom levels, and book totals (`193 books · 53 authors`).

## Components

Component implementations live as individual HTML sticker sheet files in
`components/`. Each file contains the canonical, styled HTML components with
`<!-- COMPONENT: name -->` comment markers. Read each file before use.

- **Button** → `@components/button.html` — `button-primary`, `button-icon`, `button-with-icon`
- **Card** → `@components/card.html` — `card-elevated`, `card-action`, `card-interactive`, `card-interactive-2`
- **Input Field** → `@components/input-field.html` — `input-field-text`, `input-field-icon`
- **Typography** → `@components/typography.html` — `typography-display`, `typography-body`, `typography-label`


## Stitch screens (project projects/17550516078442366164, verified Raff)
- My Library — All Books / Continue Reading / Recently Added
- Tools (partial: categories Create & Edit, Review & Compare, Forms & Signatures, Protect & Standardize, Customize & Automate; Pinned Tools)
- PDF Reader
- Tags Modal
- Settings: General & Interface, Appearance, Documents & View, Comments, Fill & Sign, JavaScript, AI Integrations (Library Folder is its own tab)

## Diff vs previous Raff UI (applied this round)
- Colors: neutral black #0E0E0E/#161616/#1C1C1C/#2A2A2A + lime #C6F24E -> charcoal-olive #0E100C/#171A14/#1C1F18/#363B2E outline + electric lime #B8EA27, on-primary #151F00, text #E8EAE2, muted #A9AFA0.
- Shape: radius 8 buttons/inputs/nav, 12 cards/panels, 6 chips/covers, 16 large, full pills (already close; tokens now named).
- Spacing: 4/8 grid, page margin 24, gutters 16/24, section 40, sidebar 240 (previous page padding 32/card gap 20).
- Typography: Albert Sans headlines/nav, Commissioner body/labels, Source Code Pro paths/pages/shortcuts (bundled 28 Dec 2026: Albert Sans Medium/SemiBold/Bold, Commissioner Regular/Medium/SemiBold, Source Code Pro Regular/Medium, all OFL-1.1 in assets/fonts/; Inter + system/craft Arabic fallbacks kept behind them).
- Home: Stitch still shows Change folder; Sayed overrode 28 Dec: removed from Home, Settings only.
- Settings General: Stitch shows folder card; Sayed overrode: folder only in Library Folder tab.
- Tools: Stitch adds category grouping + Pinned Tools + subtitle; existing Raff tools kept, no feature change.
- Reader/Tags: structure matches current Raff (menus row separate from tool tabs; tags modal existing+new).

## Standing rules (Sayed, 28 Dec 2026)
- This Stitch design system is Raff's standard.
- Do NOT replace existing icons with Stitch icons. New icons only where none exists.
- Header/tabs: h-11 (44px), surface-container-lowest, border-b outline-variant, px 16.

## Approved color system (28 Dec 2026, supersedes Stitch colors)
Dark: bg #0D0D0D, sidebar #101010, cards #171717, elevated #1E1E1E, hover #252525, text #F0EEE8, secondary #A09F98, muted #6F6F69, border #292929, olive #87966A, terracotta #C08060.
Light: bg #F4F2EC, sidebar #EEECE5, cards #FFFEFA, elevated #FFFFFF, hover #E9E6DC, text #252720, secondary #77776F, muted #99978F, border #DEDCD3, olive #65734F, terracotta #B87554.
Only Appearance Mode Light/Dark/System, fixed palettes, no themes.
