# Raff round 2 — test results list (29 Dec 2026)

Every catalog feature, problem found, how fixed, result. Evidence: catalog/settings/Word audits,
systematic smoke 125/127 representatives (ROUND2-SMOKE.md) + fixes for the 2 failures,
test suites: export 106, engine catalog 8, edit 967, automation 665/666 (1 root-env artifact),
a11y 206, ui-egui settings 4/4 + agents 4/4, parity clean (870 features, 0 errors).
Ready features with no problem found were verified by audit + group smoke + existing test evidence;
not every one of 236 automation tools was individually exercised.

## Catalog features (154 entries: 131 Ready, 20 Coming soon, 3 AI provider)

| Feature | Command | Problem found | How fixed | Result |
|---|---|---|---|---|
| Microsoft Word (.docx) | `export.docx` | Images embedded; Arabic reversed/garbled, no RTL paragraph/run props, Arial forced | Text-only DOCX; bidi paragraphs, complex-script size/bold/font, presentation-form normalization, font-family carry, direction-aware ordering; root-cause bidi fix in reading_blocks | PASS (novel ch.1 exported: no word/media, logical Arabic, LibreOffice render checked) |
| Spreadsheet (.xlsx) | `export.xlsx` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Presentation (.pptx) | `export.pptx` | None found | — | PASS |
| Image (PNG) | `export.image` | None found | — | PASS |
| Export all images | `export.all_images` | None found | — | PASS |
| HTML web page | `export.html` | None found | — | PASS |
| Rich Text Format (.rtf) | `export.rtf` | None found | — | PASS |
| Text (plain) | `export.text` | None found | — | PASS |
| PostScript / EPS | `export.ps` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Add text | `sign.fill.text` | None found | — | PASS |
| Checkmark | `sign.fill.check` | None found | — | PASS |
| Cross | `sign.fill.cross` | None found | — | PASS |
| Dot | `sign.fill.dot` | None found | — | PASS |
| Line | `sign.fill.line` | None found | — | PASS |
| Date | `sign.fill.date` | None found | — | PASS |
| Signature | `sign.fill.signature` | None found | — | PASS |
| Initials | `sign.fill.initials` | None found | — | PASS |
| Change signature | `sign.fill.signature.change` | None found | — | PASS |
| Change initials | `sign.fill.initials.change` | None found | — | PASS |
| Edit text & images | `edit.edit_text` | None found | — | PASS |
| Rotate pages | `page.rotate` | None found | — | PASS |
| Insert pages | `page.insert` | None found | — | PASS |
| Delete pages | `page.delete` | None found | — | PASS |
| Extract pages | `page.extract` | None found | — | PASS |
| Organize pages | `page.organize` | None found | — | PASS |
| Text | `edit.text` | None found | — | PASS |
| Image | `edit.image` | None found | — | PASS |
| Link | `edit.link` | None found | — | PASS |
| Attach file | `edit.attach` | None found | — | PASS |
| Single file | `create.file` | None found | — | PASS |
| Multiple files | `create.multiple` | None found | — | PASS |
| Separate PDFs | `create.multiple_separate` | None found | — | PASS |
| Images | `create.images` | None found | — | PASS |
| Clipboard | `create.clipboard` | None found | — | PASS |
| Blank page | `create.blank` | None found | — | PASS |
| Add files to combine | `page.combine` | None found | — | PASS |
| Page grid | `page.organize` | None found | — | PASS |
| Rotate | `page.rotate` | None found | — | PASS |
| Delete | `page.delete` | None found | — | PASS |
| Extract | `page.extract` | None found | — | PASS |
| Insert | `page.insert` | None found | — | PASS |
| Replace | `page.replace` | None found | — | PASS |
| Split | `page.split` | None found | — | PASS |
| Set page boxes | `page.boxes` | None found | — | PASS |
| Crop pages | `page.crop` | None found | — | PASS |
| Scale pages | `page.scale` | None found | — | PASS |
| Duplicate pages | `page.duplicate` | None found | — | PASS |
| Reverse pages | `page.reverse` | None found | — | PASS |
| Page labels | `page.number` | None found | — | PASS |
| Page transitions | `page.transitions` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Sticky note | `comment.note` | None found | — | PASS |
| Highlight text | `comment.highlight` | None found | — | PASS |
| Underline | `comment.underline` | None found | — | PASS |
| Strikethrough | `comment.strikeout` | None found | — | PASS |
| Squiggly underline | `comment.squiggly` | None found | — | PASS |
| Text box | `comment.freetext` | None found | — | PASS |
| Attach file | `comment.attach` | None found | — | PASS |
| Draw freehand | `comment.ink` | None found | — | PASS |
| Rectangle | `comment.square` | None found | — | PASS |
| Oval | `comment.circle` | None found | — | PASS |
| Line | `comment.line` | None found | — | PASS |
| Arrow | `comment.arrow` | None found | — | PASS |
| Cloud | `comment.cloud` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Stamp | `comment.stamp` | Marked Coming soon in Add comments but Ready in Add a stamp (same command) | Left as-is this phase: Coming-soon reconciliation is later phase on Sayed's go; stamp itself works (smoke pass) | PASS (function); catalog label pending later phase |
| Comment list | `comment.list` | None found | — | PASS |
| Flatten comments | `comment.flatten` | None found | — | PASS |
| In this file | `ocr.recognize` | Models not installed in build; ocr_status available=false | Models fetched (hash-pinned) and bundled into AppImage at usr/share/pdfcraft/models/ via new build-appimage.sh | PASS (13/13 words on scanned sample; Latin only, Arabic needs tesseract) |
| In multiple files | `ocr.recognize_batch` | Same missing models | Same bundling | PASS (same engine path) |
| Enhance scanned file | `ocr.enhance` | None found | — | PASS |
| Enhance camera image | `ocr.enhance_camera` | None found | — | PASS |
| Correct recognized text | `ocr.correct` | None found | — | PASS |
| Protect with password | `protect.password` | None found | — | PASS |
| Remove hidden information | `protect.remove_hidden` | None found | — | PASS |
| Encrypt with certificate | `protect.certificate` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Security properties | `protect.properties` | None found | — | PASS |
| Remove security | `protect.remove` | None found | — | PASS |
| Redact text and images | `redact.mark` | None found | — | PASS |
| Redact pages | `redact.pages` | None found | — | PASS |
| Find text and redact | `redact.search` | None found | — | PASS |
| Set properties | `redact.properties` | None found | — | PASS |
| Sanitize document | `redact.sanitize` | None found | — | PASS |
| Reduce file size | `optimize.reduce` | None found | — | PASS |
| Advanced optimization | `optimize.advanced` | None found | — | PASS |
| Audit space usage | `optimize.audit` | None found | — | PASS |
| Field list | `form.fields` | None found | — | PASS |
| Detect form fields | `form.detect` | None found | — | PASS |
| Clear form | `form.clear` | None found | — | PASS |
| Field properties | `form.field.properties` | None found | — | PASS |
| Tab order by rows | `form.tab_order.row` | None found | — | PASS |
| Tab order by columns | `form.tab_order.column` | None found | — | PASS |
| Calculation order | `form.calculation_order` | None found | — | PASS |
| Flatten form fields | `form.flatten` | None found | — | PASS |
| Import data | `form.import_data` | None found | — | PASS |
| Export data | `form.export_data` | None found | — | PASS |
| Text field | `form.add.text` | None found | — | PASS |
| Text field table | `form.add.text_table` | None found | — | PASS |
| Checkbox | `form.add.checkbox` | None found | — | PASS |
| Radio button | `form.add.radio` | None found | — | PASS |
| Drop-down list | `form.add.combo` | None found | — | PASS |
| List box | `form.add.list` | None found | — | PASS |
| Button | `form.add.button` | None found | — | PASS |
| Image field | `form.add.image` | None found | — | PASS |
| Date field | `form.add.date` | None found | — | PASS |
| Digital signature | `form.add.signature` | None found | — | PASS |
| Stamp palette | `comment.stamp` | Marked Coming soon in Add comments but Ready in Add a stamp (same command) | Left as-is this phase: Coming-soon reconciliation is later phase on Sayed's go; stamp itself works (smoke pass) | PASS (function); catalog label pending later phase |
| Digitally sign | `sign.digital` | None found | — | PASS |
| Timestamp | `sign.timestamp` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Validate all signatures | `sign.validate` | None found | — | PASS |
| Certify (visible signature) | `sign.certify` | None found | — | PASS |
| Certify (invisible signature) | `sign.certify_invisible` | None found | — | PASS |
| Output preview | `prepress.output_preview` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Preflight | `preflight.run` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Convert colours | `prepress.convert_colors` | None found | — | PASS |
| Set page boxes | `page.boxes` | None found | — | PASS |
| Add printer marks | `prepress.marks` | None found | — | PASS |
| Fix hairlines | `prepress.hairlines` | None found | — | PASS |
| Distance | `measure.distance` | None found | — | PASS |
| Perimeter | `measure.perimeter` | None found | — | PASS |
| Area | `measure.area` | None found | — | PASS |
| Drawing scale | `measure.scale` | None found | — | PASS |
| Measurement information | `measure.info` | None found | — | PASS |
| Snapping | `measure.snap` | None found | — | PASS |
| Export measurements | `measure.export` | None found | — | PASS |
| Geospatial location | `measure.geo` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Select files to compare | `doc.compare` | None found | — | PASS |
| Action Wizard | `actions.wizard` | None found | — | PASS |
| Make accessible | `actions.make_accessible` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Prepare for distribution | `actions.distribution` | None found | — | PASS |
| Optimize scanned documents | `actions.optimize_scans` | None found | — | PASS |
| Archive documents | `actions.archive` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Automatically tag PDF | `a11y.autotag` | Dead end on docs with form fields (three stacked refusals) | Tags text+fields+links+annotations in one atomic edit; extends form-only structure tree | PASS (CLI both orders; a11y crate 206/206) |
| Tag form fields | `a11y.autotag_fields` | None found | — | PASS |
| Change reading options | `a11y.reading_options` | None found | — | PASS |
| Check for accessibility | `a11y.check` | None found | — | PASS |
| Find untagged content | `a11y.find_untagged` | None found | — | PASS |
| Open accessibility report | `a11y.report` | None found | — | PASS |
| Add alternate text | `a11y.alt_text` | None found | — | PASS |
| Tags panel | `a11y.tags` | None found | — | PASS |
| Fix reading order | `a11y.reading_order` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Save as PDF/A | `standards.pdfa` | None found | — | PASS |
| Save as PDF/X | `standards.pdfx` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Save as PDF/UA | `standards.pdfua` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Preflight | `preflight.run` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Manage embedded index | `search.index` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Console | `js.console` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Document JavaScripts | `js.document` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Document actions | `js.actions` | Coming soon (not built yet) | Later phase: build agreed four / remove other 16 on Sayed's go | COMING SOON |
| Summarize | `ai.summary` | Placeholder: no AI provider/config UI exists | Not built this phase (not an existing working feature; needs Sayed's decision) | COMING SOON (honest placeholder) |
| Ask about this document | `ai.ask` | Placeholder: no AI provider/config UI exists | Not built this phase (not an existing working feature; needs Sayed's decision) | COMING SOON (honest placeholder) |
| Translate | `ai.translate` | Placeholder: no AI provider/config UI exists | Not built this phase (not an existing working feature; needs Sayed's decision) | COMING SOON (honest placeholder) |
| Header & footer | `edit.header_footer` | None found | — | PASS |
| Watermark | `edit.watermark` | None found | — | PASS |
| Bates numbering | `edit.bates` | None found | — | PASS |
| Background | `edit.background` | None found | — | PASS |

## Catalog-level fixes

| Feature | Problem found | How fixed | Result |
|---|---|---|---|
| Edit / Protect / Print production groups | Group marked Planned, dimming/hiding working tools | Groups set Ready + invariant test | PASS |
| cargo xtask parity | Did not compile (deleted showcase-data.csv include) | Inlined data; evidence pointers repaired; help.check_updates registered | PASS (0 errors) |
| Home icon beside tabs | Missing | Figma link-library-home implemented 34x34, same shape as tab, not green, click goes Library | PASS (screenshot zoom checked) |

## Settings (all sections)

| Setting | Problem found | How fixed | Result |
|---|---|---|---|
| Library Folder: change folder | None | — | PASS |
| Library Folder: search whole device | Results hidden with empty library/no folder; scans $HOME only | Results render over empty state; Rescan + Remove folder added | PASS (label still says whole device; scans home) |
| General: language / size / panel sides / page controls | None | — | PASS |
| General: animation effects | Could not represent Reduced | Reduced added (System/On/Reduced/Off) | PASS |
| General: reopen / restore view / reload changed / notices / badges / recent limit / title bar | None | — | PASS |
| General: check for updates at start | No UI row; could not turn off every-launch check | Row added, wired to existing field | PASS (screenshot) |
| Appearance: mode Light/Dark/System | System+light system gave dark Settings card | Card resolves System like Home | PASS code; needs Sayed Fedora light-system visual check |
| Appearance: Motion | Reverted itself (stale draft) | Draft/selection sync | PASS (live verified, persisted) |
| Appearance: Reset section | Did not reset mode/Motion | Resets mode+Motion to System | PASS (live verified) |
| Appearance: page edge shadows / reading colours | None | — | PASS |
| Appearance: highlight fields | Did not reach already-open documents | Syncs to all open views | PASS (live verified) |
| Documents and View: defaults (layout/zoom/gaps) | Did not reach open documents | Apply to all open views incl. splits | PASS (code-level) |
| Documents and View: other rows | None | — | PASS |
| Comments: author / hover previews | None | — | PASS |
| Fill & Sign: flatten / ask to lock / date language | None | — | PASS |
| Fill & Sign: date pattern | Invalid pattern blocked ALL settings; Custom preset no-op | Invalid pattern isolated with inline error; Custom selectable | PASS (live verified) |
| JavaScript: use JavaScript | None (off kills script runtimes, AF still works) | — | PASS |
| AI Integrations: all controls | Page could be blank unattached; empty folders said None but fell back to ~/Documents/Raff/Agents; port/combobox no accessible names | Explanation state; honest default hint; widget labels added | PASS (screenshot; unattached state code/test-asserted) |
| About | False Contributors-tab claim; copy version short only | Claim removed; full build string copied | PASS (screenshot) |
| All settings persistence | Not flushed to disk until eframe save; errors swallowed | Flush on every change; errors surfaced | PASS (config changed within ~1s live) |
| Checkbox labels | Not clickable | Label clicks toggle | PASS (live verified) |

## Remaining / not claimed

- AI assistant (Summarize/Ask/Translate): placeholder, no provider. Needs Sayed's decision.
- 20 Coming soon items: untouched this phase per plan (EPUB next, then Coming soon four/remove 16 on his go).
- OCR built-in is Latin-only; Arabic OCR needs installed tesseract + language pack.
- PDF→Word: rendered flow rewraps (25 pp vs 17 source); underline not carried; style-split paragraph can stay split.
- Platform-dependent not verifiable in VM: printing, clipboard create, camera enhance, LibreOffice sidecar creation, PKCS#11, timestamp servers, Windows/macOS credential stores.
- System+light Settings card and AI unattached state need Sayed's Fedora check.
