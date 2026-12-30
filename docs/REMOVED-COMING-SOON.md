# Removed "Coming soon" tools

Removed from the program in Raff 0.26.0 (30 December 2026), by Sayed's order:
the All tools catalogue now lists only tools that work in the build. These
sixteen entries were listed as "Coming soon" (Planned) and did not work, so
they are gone from the catalogue, the tool panels and the menus. This list is
kept for future reference only; it is not a promise that any of them will
return, and the parity file (`parity/acrobat-features.toml`) still tracks the
underlying Acrobat features honestly.

The four other "Coming soon" entries were built instead and are Ready:
Spreadsheet (.xlsx) export (`export.xlsx`), Make accessible
(`actions.make_accessible`), Fix reading order (`a11y.reading_order`) and the
JavaScript Console (`js.console`).

| Removed entry | Former catalogue command | Was listed under | Former milestone |
| --- | --- | --- | --- |
| PostScript/EPS | `export.ps` | Export a PDF | M10 |
| Page transitions | `page.transitions` | Organize pages | M4 |
| Cloud | `comment.cloud` | Add comments ▸ Drawing | M5 |
| Stamp (duplicate entry only) | `comment.stamp` | Add comments ▸ Drawing | M5 |
| Encrypt with certificate | `protect.certificate` | Protect a PDF | M8 |
| Timestamp | `sign.timestamp` | Certificates | M9 |
| Output preview | `prepress.output_preview` | Print production | M11 |
| Preflight | `preflight.run` | Print production | M11 |
| Geospatial | `measure.geo` | Measure objects | M12 |
| Archive documents | `actions.archive` | Action Wizard | M13 |
| PDF/X | `standards.pdfx` | Standards | M11 |
| PDF/UA | `standards.pdfua` | Standards | M11 |
| Preflight | `preflight.run` | Standards | M11 |
| Manage embedded index | `search.index` | Add search index (whole group removed) | M12 |
| Document JavaScripts | `js.document` | JavaScript | M6 |
| Document actions | `js.actions` | JavaScript | M6 |

Notes on what remains:

- **Stamp**: only the duplicate "Coming soon" entry under Add comments was
  removed. The working Stamp palette (its own "Add a stamp" tool, same
  `comment.stamp` command) stays.
- **Document JavaScripts / Document actions**: only the catalogue entries were
  removed. The working Document JavaScripts dialog and its automation
  (`js_document_scripts`, `js_set_document_script`) stay, reached from the
  menus; the JavaScript tool now lists the working Console.
- **Encrypt with certificate** is distinct from password protection and
  Security properties, which stay. **Timestamp** is distinct from digital
  signing, validation and certifying, which stay.
- **Preflight** was listed twice (Print production and Standards); both
  entries were removed. The existing PDF/A verify/convert and print-readiness
  checks stay; they are not a preflight profile runner and are not presented
  as one.
- **PDF/X and PDF/UA**: no conversion or identification is offered. The
  accessibility checker and Make accessible do not certify PDF/UA.
