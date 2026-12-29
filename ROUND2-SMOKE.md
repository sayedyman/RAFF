# Raff round 2 — systematic feature smoke (29 Dec 2026)

Method: built `target/debug/pdfcraft-cli` (debug, CRAFT_I18N_DIR=$HOME/workspace/craft-i18n CRAFT_I18N_REQUIRED=1),
generated a 3-page sample PDF by hand (text, RGB image XObject, AcroForm text field `name_field`,
sticky-note + highlight annotations, URI link, outline bookmark), then drove the automation tools
through `pdfcraft-cli mcp --headless --root /tmp/raff-smoke` (one persistent session; mutating groups
each opened a fresh copy of the sample), plus the CLI subcommands directly. A row passes when the
tool returns without error; result summaries are truncated. Untested tools are NOT claimed to pass:
236 automation tools exist, this run exercised the representatives below.

**Total: 125/127 passed.**

## Per catalog group

| group | passed/tried |
|---|---|
| core | 10/10 |
| export | 8/8 |
| fill_sign | 4/4 |
| edit | 10/10 |
| create | 3/3 |
| combine | 1/1 |
| organize | 11/11 |
| comment | 6/6 |
| stamp | 1/1 |
| scan | 5/6 |
| protect | 4/4 |
| redact | 5/5 |
| compress | 4/4 |
| form | 7/7 |
| certificate | 6/6 |
| print_production | 8/8 |
| measure | 5/5 |
| compare | 4/4 |
| actions | 2/2 |
| accessibility | 5/6 |
| standards | 3/3 |
| javascript | 3/3 |
| cli | 10/10 |

Catalog groups covered: export, fill_sign, edit, create, combine, organize, comment, stamp, scan,
protect, redact, compress, form, certificate, print_production, measure, compare, actions,
accessibility, standards (all Ready groups), plus core/viewing, CLI subcommands, and javascript
(catalog Planned, tool exists and ran). Not covered: ai (Provider), search_index (Planned).
Within groups only representative commands were tried; e.g. most comment types, field types,
bookmark operations, layer/3D/XFA tools were not exercised.

## Failures (2)

- `scan/ocr_recognize`: text recognition models are not installed in this build/environment
  (`ocr_status` reports available=false, engines runnable=false). OCR cannot run until models ship.
- `accessibility/accessibility_autotag_apply`: on the sample (which has a form field) it refuses:
  first "form fields need their own tags"; after `accessibility_autotag_form_fields` (passed) it
  refuses again with "the document already has a structure tree". Probe: deleting the field first
  still refuses with the form-fields message. So autotagging a document with a form field has no
  working sequence through these tools.

## Notes

- `standards/pdfa_convert` ran but result `compliant: false` (sample uses unembedded Helvetica).
- `certificate/sign_list` on the signed file: count=1, `all_valid: false` (self-signed, untrusted).
- `redact/verify_secretword_removed`: text_extract after redact_apply no longer contains the word.
- `print_production/printers`: 0 printers on this machine (no print attempted).
- `scan/page_enhance_scan`: page correctly reported not_scanned (no scan image).

## Raw results

| group | command/tool | result | notes |
|---|---|---|---|
| core | doc_open | PASS | fresh copy {"dirty": false, "doc": 1, "editable": true, "encrypted": false, "name": "work1.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work1.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_ref |
| core | doc_info | PASS |  {"annotations": [{"author": "Smoke", "contents": "A sticky note comment", "in_reply_to": null, "modified": null, "name": null, "page": 1, "rect": [400.0, 72.0, 420.0, 92.0], "type": "Text"}, {"author": "Smoke", "contents |
| core | text_extract | PASS |  {"pages": [{"page": 1, "text": "Raff Smoke Sample\nHello searchable world. The quick brown fox.\nSecond line with secretword inside.\nInitial"}, {"page": 2, "text": "Page Two Heading\nMore text on page two for searching. |
| core | text_find | PASS |  {"complete": true, "count": 1, "matches": [{"page": 1, "rects": [[107.78399658203125, 100.80000305175781, 176.25799560546875, 114.80000305175781]], "text": "searchable"}], "query": "searchable", "warning_count": 0, "warn |
| core | text_word_count | PASS |  {"pages": [{"counts": {"characters": 106, "characters_without_spaces": 91, "words": 16}, "page": 1}, {"counts": {"characters": 53, "characters_without_spaces": 44, "words": 10}, "page": 2}, {"counts": {"characters": 27,  |
| core | page_render | PASS |   |
| core | bookmark_list | PASS |  {"bookmarks": [{"children": [], "destination": {"fit": "XYZ", "left": 0.0, "top": 0.0, "zoom": null}, "open": false, "page": 1, "path": [1], "title": "Chapter One"}], "next": null, "truncated": false} |
| core | link_list | PASS |  {"count": 1, "links": [{"index": 3, "page": 1, "rect": [72.0, 127.0, 320.0, 152.0], "url": "https://example.com/", "visible": true}]} |
| core | content_list | PASS |  {"count": 0, "items": []} |
| core | command_list | PASS |  {"commands": [{"enabled": false, "id": "view.select_tool", "label": "Select", "menu": null, "params": null, "shortcut": "V", "tool": null}, {"enabled": false, "id": "view.hand_tool", "label": "Hand", "menu": null, "param |
| export | doc_export_office | PASS |  {"bytes": 5286, "format": "docx", "path": "/tmp/raff-smoke/out/export.docx", "truncated": false, "truncated_pages": []} |
| export | doc_export_office | PASS |  {"bytes": 9092, "format": "pptx", "path": "/tmp/raff-smoke/out/export.pptx", "truncated": false, "truncated_pages": []} |
| export | doc_export_office | PASS |  {"bytes": 873, "format": "html", "path": "/tmp/raff-smoke/out/export.html", "truncated": false, "truncated_pages": []} |
| export | doc_export_office | PASS |  {"bytes": 2007, "format": "rtf", "path": "/tmp/raff-smoke/out/export.rtf", "truncated": false, "truncated_pages": []} |
| export | doc_export_office | PASS |  {"bytes": 205, "format": "md", "path": "/tmp/raff-smoke/out/export.md", "truncated": false, "truncated_pages": []} |
| export | doc_export_text | PASS |  {"bytes": 191, "pages": 3, "path": "/tmp/raff-smoke/out/export.txt"} |
| export | doc_export_images | PASS |  {"count": 3, "files": ["/tmp/raff-smoke/out/imgs/work1_page_1.png", "/tmp/raff-smoke/out/imgs/work1_page_2.png", "/tmp/raff-smoke/out/imgs/work1_page_3.png"]} |
| export | doc_export_all_images | PASS |  {"count": 1, "files": [{"height": 8, "page": 1, "path": "/tmp/raff-smoke/out/allimgs/work1_Page_1_Image_1.png", "width": 8}], "skipped": []} |
| fill_sign | doc_open | PASS | fresh copy {"dirty": false, "doc": 2, "editable": true, "encrypted": false, "name": "work2.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work2.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_ref |
| fill_sign | fill_sign_add | PASS |  {"dirty": true, "doc": 2, "editable": true, "encrypted": false, "name": "work2.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work2.pdf", "read_only_reason": null, "redo": null, "undo": "Add text"} |
| fill_sign | fill_sign_add | PASS |  {"dirty": true, "doc": 2, "editable": true, "encrypted": false, "name": "work2.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work2.pdf", "read_only_reason": null, "redo": null, "undo": "Add checkmark"} |
| fill_sign | fill_sign_add | PASS |  {"dirty": true, "doc": 2, "editable": true, "encrypted": false, "name": "work2.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work2.pdf", "read_only_reason": null, "redo": null, "undo": "Add text"} |
| edit | doc_open | PASS | fresh copy {"dirty": false, "doc": 3, "editable": true, "encrypted": false, "name": "work3.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work3.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_ref |
| edit | page_add_text | PASS |  {"dirty": true, "doc": 3, "editable": true, "encrypted": false, "index": 1, "name": "work3.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work3.pdf", "read_only_reason": null, "redo": null, "undo": "Add text"} |
| edit | page_add_image | PASS |  {"dirty": true, "doc": 3, "editable": true, "encrypted": false, "index": 2, "name": "work3.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work3.pdf", "read_only_reason": null, "rect": [300.0, 200.0, 380.0, 280.0], "redo" |
| edit | text_replace | PASS |  {"changed": true, "dirty": true, "doc": 3, "editable": true, "encrypted": false, "name": "work3.pdf", "pages": [1], "path": "/tmp/raff-smoke/out/work3.pdf", "read_only_reason": null, "redo": null, "replaced": 1, "skipped |
| edit | attachment_add | PASS |  {"document": {"dirty": true, "doc": 3, "editable": true, "encrypted": false, "name": "work3.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work3.pdf", "read_only_reason": null, "redo": null, "undo": "Attach note.txt"}, " |
| edit | link_add | PASS |  {"dirty": true, "doc": 3, "editable": true, "encrypted": false, "name": "work3.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work3.pdf", "read_only_reason": null, "redo": null, "undo": "Add link"} |
| edit | doc_header_footer | PASS |  {"dirty": true, "doc": 3, "editable": true, "encrypted": false, "name": "work3.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work3.pdf", "read_only_reason": null, "redo": null, "undo": "Add header & footer"} |
| edit | doc_watermark | PASS |  {"dirty": true, "doc": 3, "editable": true, "encrypted": false, "name": "work3.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work3.pdf", "read_only_reason": null, "redo": null, "undo": "Add watermark"} |
| edit | doc_background | PASS |  {"dirty": true, "doc": 3, "editable": true, "encrypted": false, "name": "work3.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work3.pdf", "read_only_reason": null, "redo": null, "undo": "Add background"} |
| edit | text_lines | PASS |  {"count": 7, "lines": [{"font": "Helvetica", "line": 1, "rect": [72.0, 50.4, 285.41, 78.0], "size": 24.0, "text": "Raff Smoke Sample"}, {"font": "Helvetica", "line": 2, "rect": [72.0, 99.4, 345.87, 115.5], "size": 14.0,  |
| create | doc_create | PASS |  {"dirty": true, "doc": 4, "editable": true, "encrypted": false, "name": "blank.pdf", "pages": 2, "path": null, "read_only_reason": null, "redo": null, "undo": null} |
| create | doc_create | PASS |  {"dirty": true, "doc": 5, "editable": true, "encrypted": false, "name": "fromtext.pdf", "pages": 1, "path": null, "read_only_reason": null, "redo": null, "undo": null} |
| create | doc_create | PASS |  {"dirty": true, "doc": 6, "editable": true, "encrypted": false, "name": "fromimage.pdf", "pages": 1, "path": null, "read_only_reason": null, "redo": null, "undo": null} |
| combine | doc_combine | PASS |  {"bytes": 2237, "path": "/tmp/raff-smoke/out/combined.pdf", "renamed_fields": [["name_field", "name_field-1"]]} |
| organize | doc_open | PASS | fresh copy {"dirty": false, "doc": 7, "editable": true, "encrypted": false, "name": "work4.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work4.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_ref |
| organize | page_rotate | PASS |  {"dirty": true, "doc": 7, "editable": true, "encrypted": false, "name": "work4.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work4.pdf", "read_only_reason": null, "redo": null, "rotated": 1, "undo": "Rotate page"} |
| organize | page_duplicate | PASS |  {"dirty": true, "doc": 7, "editable": true, "encrypted": false, "name": "work4.pdf", "pages": 4, "path": "/tmp/raff-smoke/out/work4.pdf", "read_only_reason": null, "redo": null, "undo": "Duplicate page"} |
| organize | page_reverse | PASS |  {"dirty": true, "doc": 7, "editable": true, "encrypted": false, "name": "work4.pdf", "pages": 4, "path": "/tmp/raff-smoke/out/work4.pdf", "read_only_reason": null, "redo": null, "undo": "Reverse pages"} |
| organize | page_insert_blank | PASS |  {"dirty": true, "doc": 7, "editable": true, "encrypted": false, "name": "work4.pdf", "pages": 5, "path": "/tmp/raff-smoke/out/work4.pdf", "read_only_reason": null, "redo": null, "undo": "Insert blank page"} |
| organize | page_number | PASS |  {"dirty": true, "doc": 7, "editable": true, "encrypted": false, "labels": ["A-1", "A-2", "A-3", "4", "5"], "name": "work4.pdf", "pages": 5, "path": "/tmp/raff-smoke/out/work4.pdf", "read_only_reason": null, "redo": null, |
| organize | page_extract | PASS |  {"bytes": 1046, "path": "/tmp/raff-smoke/out/extracted.pdf"} |
| organize | doc_split | PASS |  {"files": [{"first_page": 1, "last_page": 1, "path": "/tmp/raff-smoke/out/split/work4-part1.pdf"}, {"first_page": 2, "last_page": 2, "path": "/tmp/raff-smoke/out/split/work4-part2.pdf"}, {"first_page": 3, "last_page": 3, |
| organize | page_delete | PASS |  {"dirty": true, "doc": 7, "editable": true, "encrypted": false, "name": "work4.pdf", "pages": 4, "path": "/tmp/raff-smoke/out/work4.pdf", "read_only_reason": null, "redo": null, "undo": "Delete page"} |
| organize | page_set_box | PASS |  {"dirty": true, "doc": 7, "editable": true, "encrypted": false, "name": "work4.pdf", "page_sizes": [[500.0, 700.0], [612.0, 792.0], [612.0, 792.0], [792.0, 612.0]], "pages": 4, "path": "/tmp/raff-smoke/out/work4.pdf", "r |
| organize | page_scale | PASS |  {"dirty": true, "doc": 7, "editable": true, "encrypted": false, "name": "work4.pdf", "notes": ["Content that pops more graphics states than it pushes can escape the scaling.", "Thumbnails are not rescaled."], "page_sizes |
| comment | doc_open | PASS | fresh copy {"dirty": false, "doc": 8, "editable": true, "encrypted": false, "name": "work5.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work5.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_ref |
| comment | comment_list | PASS |  {"comments": [{"author": "Smoke", "color": null, "contents": "A sticky note comment", "group": [], "id": null, "index": 2, "intent": null, "locked": false, "marked": false, "marked_by": [], "modified": null, "opacity": 1 |
| comment | comment_add | PASS |  {"comment": {"id": "4f890878-d659-455b-8b0e-ac673eca9452", "index": 5, "page": 1}, "dirty": true, "doc": 8, "editable": true, "encrypted": false, "name": "work5.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work5.pdf",  |
| comment | comment_add | PASS |  {"comment": {"id": "a67081fa-e9cf-4e45-8bd9-5f32efaca767", "index": 7, "lines": 1, "page": 1}, "dirty": true, "doc": 8, "editable": true, "encrypted": false, "name": "work5.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/ |
| comment | comment_add | PASS |  {"comment": {"id": "81432ff0-f056-4acd-9f3a-1ea6edb22d88", "index": 8, "page": 1}, "dirty": true, "doc": 8, "editable": true, "encrypted": false, "name": "work5.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work5.pdf",  |
| comment | comments_summarize | PASS |  {"bytes": 984, "document": {"dirty": true, "doc": 9, "editable": true, "encrypted": false, "name": "Summary of comments on work5.pdf", "pages": 1, "path": null, "read_only_reason": null, "redo": null, "undo": null}} |
| stamp | stamp_custom | PASS |  {"dirty": true, "doc": 8, "editable": true, "encrypted": false, "name": "work5.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work5.pdf", "read_only_reason": null, "redo": null, "undo": "Add stamp"} |
| scan | ocr_status | PASS |  {"available": false, "engines": [{"available": false, "id": "ocrs", "unavailable": "the text recognition models are not installed (reinstall PdfCraft, or set PDFCRAFT_MODELS to the folder that holds them)"}, {"available" |
| scan | ocr_engines | PASS |  {"engines": [{"engine": "ocrs", "label": null, "languages": ["en"], "name": "ocrs", "runnable": false, "source": "built-in", "unavailable": "the text recognition models are not installed (reinstall PdfCraft, or set PDFCR |
| scan | ocr_models | PASS |  {"models": [], "notes": [], "outside": 4, "roots": [], "shadowed": []} |
| scan | doc_open | PASS | fresh copy {"dirty": false, "doc": 10, "editable": true, "encrypted": false, "name": "work6.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work6.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_re |
| scan | page_enhance_scan | PASS |  {"dirty": false, "doc": 10, "editable": true, "encrypted": false, "images": 0, "name": "work6.pdf", "not_scanned": [1], "pages": 3, "pages_cleaned": [], "path": "/tmp/raff-smoke/out/work6.pdf", "read_only_reason": null,  |
| scan | ocr_recognize | FAIL |  the text recognition models are not installed (reinstall PdfCraft, or set PDFCRAFT_MODELS to the folder that holds them) |
| protect | doc_open | PASS | fresh copy {"dirty": false, "doc": 11, "editable": true, "encrypted": false, "name": "work7.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work7.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_re |
| protect | doc_hidden_info | PASS |  {"categories": [{"category": "metadata", "count": 3, "label": "Metadata"}, {"category": "attachments", "count": 0, "label": "File attachments"}, {"category": "comments", "count": 2, "label": "Comments and markups"}, {"ca |
| protect | doc_audit_redactions | PASS |  {"count": 0, "findings": []} |
| protect | doc_protect | PASS |  {"dirty": true, "doc": 11, "editable": true, "encrypted": true, "name": "work7.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work7.pdf", "read_only_reason": null, "redo": null, "security": {"accessibility": true, "annot |
| redact | doc_open | PASS | fresh copy {"dirty": false, "doc": 12, "editable": true, "encrypted": false, "name": "work8.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work8.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_re |
| redact | redact_mark | PASS |  {"dirty": true, "doc": 12, "editable": true, "encrypted": false, "marked": 1, "marks_pending": 1, "name": "work8.pdf", "pages": 3, "pages_marked": [1], "path": "/tmp/raff-smoke/out/work8.pdf", "read_only_reason": null, " |
| redact | redact_apply | PASS |  {"applied": 1, "dirty": true, "doc": 12, "editable": true, "encrypted": false, "identification": {"pdfa": "none", "pdfua": "none"}, "marks_pending": 0, "name": "work8.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work8. |
| redact | text_extract | PASS | verify secretword gone {"pages": [{"page": 1, "text": "Raff Smoke Sample\nHello searchable world. The quick brown fox.\nSecond line with   inside.\nInitial"}, {"page": 2, "text": "Page Two Heading\nMore text on page two for searching."}, {"pag |
| redact | verify_secretword_removed | PASS | text_extract after redact_apply {"pages": [{"page": 1, "text": "Raff Smoke Sample\nHello searchable world. The quick brown fox.\nSecond line with   inside.\nInitial"}, {"page": 2, "text": "Page Two Heading\nMore text on page two for |
| compress | doc_open | PASS | fresh copy {"dirty": false, "doc": 13, "editable": true, "encrypted": false, "name": "work9.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work9.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_re |
| compress | doc_audit_space | PASS |  {"categories": [{"bytes": 352, "category": "Images", "percent": 11.76}, {"bytes": 682, "category": "Content Streams", "percent": 22.78}, {"bytes": 116, "category": "Fonts", "percent": 3.87}, {"bytes": 0, "category": "X O |
| compress | doc_reduce | PASS |  {"bytes_after": 1844, "bytes_before": 2994, "images_refused": 0, "merged_objects": 0, "path": "/tmp/raff-smoke/out/reduced.pdf", "written": true} |
| compress | doc_optimize | PASS |  {"alternate_images": 0, "bytes_after": 1844, "bytes_before": 2994, "discarded": [], "external_bookmarks": 0, "external_links": 0, "form_actions": 0, "fragments_merged": 0, "image_bytes_after": 0, "image_bytes_before": 0, |
| form | doc_open | PASS | fresh copy {"dirty": false, "doc": 14, "editable": true, "encrypted": false, "name": "work10.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work10.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_ |
| form | form_fields | PASS |  {"count": 1, "fields": [{"field_id": 720896, "multiline": false, "name": "name_field", "page": 1, "read_only": false, "rect": [72.0, 387.0, 320.0, 412.0], "required": false, "rotation": 0, "type": "text", "value": "Initi |
| form | form_fill | PASS |  {"dirty": true, "doc": 14, "editable": true, "encrypted": false, "filled": 1, "name": "work10.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work10.pdf", "read_only_reason": null, "redo": null, "undo": "Fill in name_fiel |
| form | form_add_field | PASS |  {"dirty": true, "doc": 14, "editable": true, "encrypted": false, "field": "agree", "name": "work10.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work10.pdf", "read_only_reason": null, "redo": null, "undo": "Add field"} |
| form | form_detect_fields | PASS |  {"fields": []} |
| form | doc_export_data | PASS |  {"bytes": 591, "path": "/tmp/raff-smoke/out/formdata.fdf"} |
| form | form_reset | PASS |  {"dirty": true, "doc": 14, "editable": true, "encrypted": false, "name": "work10.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work10.pdf", "read_only_reason": null, "redo": null, "undo": "Clear form"} |
| certificate | doc_open | PASS | fresh copy {"dirty": false, "doc": 15, "editable": true, "encrypted": false, "name": "work11.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work11.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_ |
| certificate | sign_list | PASS |  {"all_valid": false, "count": 0, "signatures": [], "signed": 0} |
| certificate | sign_id_create | PASS |  {"certificate": {"email": null, "issuer": "CN=Smoke Signer", "key": "RSA 2048-bit", "name": "Smoke Signer", "self_signed": true, "serial": "0089A7083A42D79C06", "sha256": "A5 68 73 D7 7A 90 1B 81 19 84 D2 0B 86 76 6C C8  |
| certificate | sign_document | PASS |  {"bytes": 22421, "path": "/tmp/raff-smoke/out/signed.pdf", "signature": {"algorithm": "RSA 2048-bit with SHA-256", "certificate": {"email": null, "issuer": "CN=Smoke Signer", "key": "RSA 2048-bit", "name": "Smoke Signer" |
| certificate | doc_open | PASS | open signed {"dirty": false, "doc": 16, "editable": true, "encrypted": false, "name": "signed.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/signed.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_ |
| certificate | sign_list | PASS | list signatures on signed {"all_valid": false, "count": 1, "signatures": [{"algorithm": "RSA 2048-bit with SHA-256", "certificate": {"email": null, "issuer": "CN=Smoke Signer", "key": "RSA 2048-bit", "name": "Smoke Signer", "self_signed": true, " |
| print_production | doc_open | PASS | fresh copy {"dirty": false, "doc": 17, "editable": true, "encrypted": false, "name": "work12.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work12.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_ |
| print_production | print_readiness | PASS |  {"findings": [{"id": "page-trim", "message": "No page has a TrimBox, so bleed can't be measured.", "page": null, "severity": "info"}, {"id": "image-ppi", "message": "Image Im1 on page 1 is drawn at 5 ppi, below 150. Enla |
| print_production | print_inks | PASS |  {"complete": true, "dropped": 0, "inks": []} |
| print_production | printers | PASS |  {"count": 0, "printers": []} |
| print_production | doc_printer_marks | PASS |  {"dirty": true, "doc": 17, "editable": true, "encrypted": false, "name": "work12.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work12.pdf", "read_only_reason": null, "redo": null, "undo": "Add printer marks"} |
| print_production | doc_fix_hairlines | PASS |  {"elsewhere": 0, "fixed": 0, "pages": 0} |
| print_production | doc_open | PASS | fresh copy {"dirty": false, "doc": 18, "editable": true, "encrypted": false, "name": "work13.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work13.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_ |
| print_production | doc_convert_colours | PASS |  {"colours": 1, "images": 1, "images_left": 0, "loses_conformance": [], "pages": 1, "undo": "Convert colours"} |
| measure | doc_open | PASS | fresh copy {"dirty": false, "doc": 19, "editable": true, "encrypted": false, "name": "work14.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work14.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_ |
| measure | measure_distance | PASS |  {"dirty": true, "doc": 19, "editable": true, "encrypted": false, "name": "work14.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work14.pdf", "read_only_reason": null, "redo": null, "undo": "Measure distance"} |
| measure | measure_area | PASS |  {"dirty": true, "doc": 19, "editable": true, "encrypted": false, "name": "work14.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work14.pdf", "read_only_reason": null, "redo": null, "undo": "Measure area"} |
| measure | measure_list | PASS |  {"count": 2, "measurements": [{"author": "PdfCraft", "id": "de80a75b-463a-4455-87e7-749c08f17efe", "index": 5, "label": "", "page": 1, "points": [[72.0, 72.0], [272.0, 72.0]], "reading": {"angle": 0.0, "area": 0.0, "delt |
| measure | measure_export | PASS |  {"count": 2, "path": "/tmp/raff-smoke/out/measures.csv", "truncated": false, "unsupported": 0} |
| compare | doc_open | PASS | fresh copy {"dirty": false, "doc": 20, "editable": true, "encrypted": false, "name": "work15.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work15.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_ |
| compare | doc_open | PASS | fresh copy {"dirty": false, "doc": 21, "editable": true, "encrypted": false, "name": "work16.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work16.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_ |
| compare | doc_compare | PASS |  {"changes": [], "deleted": 0, "identical": true, "inserted": 0, "new_words": 30, "old_words": 30, "replaced": 0, "similarity": [], "visual": []} |
| compare | doc_compare_report | PASS |  {"bytes": 895, "path": "/tmp/raff-smoke/out/compare-report.pdf"} |
| actions | action_list | PASS |  {"actions": [{"description": "Remove hidden information and flatten comments and form fields, so recipients see only the pages.", "name": "Prepare for Distribution", "steps": [{"arg": null, "step": "remove_hidden_informa |
| actions | action_run | PASS | action=Prepare for Distribution {"action": "Prepare for Distribution", "files": [{"log": ["Remove hidden information", "Flatten comments", "Flatten form fields"], "output": "/tmp/raff-smoke/out/action-out/sample.pdf", "path": "/tmp/raff-smoke/sample.pd |
| accessibility | doc_open | PASS | fresh copy {"dirty": false, "doc": 22, "editable": true, "encrypted": false, "name": "work17.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work17.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_ |
| accessibility | accessibility_check | PASS |  {"failed": 8, "manual": 5, "passed": 18, "results": [{"category": "document", "findings": [], "name": "Accessibility permission flag", "rule": "permission-flag", "status": "passed"}, {"category": "document", "findings":  |
| accessibility | accessibility_autotag_form_fields | PASS |  {"note": "Only form widgets were tagged. Review text, figures, links, reading order, and other document content separately.", "remaining_findings": 0, "status": "passed"} |
| accessibility | accessibility_autotag_apply | FAIL |  the document already has a structure tree; review its existing tags instead |
| accessibility | accessibility_tags | PASS |  {"count": 2, "next": null, "tags": [{"actual_text": null, "alternate_text": null, "depth": 0, "generation": 0, "language": null, "object": 19, "page": null, "parent": null, "scope": null, "summary": null, "title": null,  |
| accessibility | accessibility_report | PASS |  {"failed": 6, "manual": 5, "passed": 20, "path": "/tmp/raff-smoke/out/a11y-report.html", "results": [{"category": "document", "findings": [], "name": "Accessibility permission flag", "rule": "permission-flag", "status":  |
| standards | doc_open | PASS | fresh copy {"dirty": false, "doc": 23, "editable": true, "encrypted": false, "name": "work18.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work18.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_ |
| standards | pdfa_verify | PASS |  {"compliant": false, "declared": {"output_intents": [], "pdfa": null, "pdfua": null}, "issues": [{"clause": "6.6.2.1", "fixable": true, "message": "The document has no XMP metadata", "page": null}, {"clause": "6.1.3", "f |
| standards | pdfa_convert | PASS |  {"compliant": false, "declared": {"output_intents": ["sRGB IEC61966-2.1"], "pdfa": null, "pdfua": null}, "issues": [{"clause": "6.6.2.1", "fixable": true, "message": "The document has no XMP metadata", "page": null}, {"c |
| javascript | doc_open | PASS | fresh copy {"dirty": false, "doc": 24, "editable": true, "encrypted": false, "name": "work19.pdf", "pages": 3, "path": "/tmp/raff-smoke/out/work19.pdf", "read_only_reason": null, "redo": null, "save_in_place": true, "save_in_place_ |
| javascript | js_run | PASS |  {"alerts": [], "console": [], "document_errors": [], "error": null, "requests": [], "result": "2"} |
| javascript | js_enabled | PASS |  {"enabled": true} |
| cli | info | PASS |  acroform_fields=1, annotations=2, bookmarks=1 |
| cli | text | PASS |  all 3 pages extracted |
| cli | render | PASS |  816x1056 png |
| cli | edit --rotate --title | PASS |  exit 0 |
| cli | combine | PASS |  exit 0 |
| cli | extract --pages 1,3 | PASS |  exit 0 |
| cli | split --every 1 | PASS |  3 files |
| cli | check | PASS |  {"ok": 1} |
| cli | audit | PASS |  0 findings |
| cli | tools | PASS |  236 tools listed |

## Fixes after this smoke (29 Dec 2026, later round)

- OCR: models fetched (`cargo xtask models` into git-ignored `assets/models/`, CC-BY-SA-4.0)
  and `packaging/raff/build-appimage.sh` now bundles them at `usr/share/pdfcraft/models/`
  (a searched layout) with attribution/licences. Verified: `ocr_status` available=true
  (ocrs; tesseract not installed; built-in languages: en only, Arabic needs tesseract),
  `ocr_recognize` on a scanned-text sample read all 13 words exactly and the page became
  searchable. A test AppImage packed by the script contains both models (SHA-256 matches
  ATTRIBUTION.toml); nothing published.
- Accessibility autotag: root cause was three stacked refusals (any AcroForm, any
  annotation, and the structure tree form-field tagging itself wrote). `autotag_text`
  now tags text, form widgets (/Form), links (/Link) and other annotations (/Annot) in
  one edit, and extends a form-only tree. Verified on a text+field+link+comment sample
  both orders: tags Document/H1/P/Form/Link/Annot; remaining check failures are only
  primary-language, title and field-descriptions.
- PDF→Word text-only: the two engine tests now assert no `word/media/` in DOCX while
  PPTX/HTML keep images.
