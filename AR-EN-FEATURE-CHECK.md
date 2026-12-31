# Raff Arabic + English feature check — 31 Dec 2026

Real files, trimmed to 3 pages each with Raff's own extract, then driven through the
automation CLI (`pdfcraft-cli run --script`, same engine/tools as the desktop) and
verified by reopening outputs and checking the text inside them:

- Arabic: `~/workspace/your_files/design-of-everyday-things-story/chapters-pdf/01-الباب-الذي-هزم-المصمم.pdf`
  (حين تكذب الأشياء, Chrome/Skia-printed, vocalised Arabic), pages 2-4.
  Probe sentence: «كانت يد محمد على المِقبض حين انتبه إلى الرجل الواقف بعيدًا.»
- English: `~/workspace/user/files/The-Design-of-Everyday-Things-Revised-and-Expanded-Edition.pdf`,
  pages 20-22. Probe: "trouble with doors".

Result after the fixes below: **64/64 scripted checks PASS** (table at the end).
Before the fixes the same script was 62/64, and PDF→HTML/Word/etc. Arabic was garbled
(see root cause 1; that garble is what Sayed reported).

## Root causes found and fixed

### 1. Arabic export/edit garble around every haraka (the reported HTML bug)
Chrome wraps each vocalised letter in an `/ActualText` span covering its base **and**
mark glyphs (`مِ` = 2 glyphs, one cluster). The reader only treated single-*glyph*
ActualText as inline, so a vocalised letter stayed a separate logical-order line while
its neighbours were visual-order; grouping then joined the pieces in visual order:
«ا.دًقبض حين انتبه إلى الرجل الواقف بعيمِكانت يد محمد على ال». This hit HTML, Word,
PPT, XLSX, RTF, Markdown, TXT and Edit-text paragraphs alike.
Fix: a replacement that is one RTL letter with its combining marks counts as one
cluster however many glyphs drew it (`bidi::is_single_rtl_cluster`), in both line
readers (`text_lines_in`, `reading_lines` via shared `inline_rtl_actual_text`).
A multi-letter replacement (`لا`) keeps its authoritative order, as before.
Regression test: `vocalised_letter_actual_text_stays_on_its_line` (edit crate).

### 2. Arabic watermark / header / footer refused
Marks only shaped Thai; Arabic hit "the standard fonts can't draw م".
Fix: `pdfcraft-fonts::shaped_text::bidi_pieces` (UAX #9 visual runs, Arabic/Hebrew/Thai
shaped with their faces, rest in the standard font) now backs marks
(`MarkText`, widths, refusal checks). Verified visually: diagonal «مسودة» watermark and
«صفحة ١» footer render shaped; text extracts back.
Regression test: `arabic_headers_footers_and_watermarks_are_drawn_shaped`.

### 3. Create PDF from an Arabic .txt refused
`from_text` only knew Helvetica/Inter. Fix: text with Arabic/Hebrew/Thai is set shaped
(`set_text_shaped`: word wrap measuring shaped widths, RTL paragraphs right-aligned,
Latin lines in Helvetica, ToUnicode so it copies as typed); generated-text summaries
(`from_text_escaped`) now draw Arabic instead of `[U+XXXX]`-escaping it. A character no
face draws (e.g. Chinese mixed in) is still refused by name/line.
Regression test: `text_with_arabic_is_set_shaped` (create crate).

Create/image-to-PDF already existed on desktop (File ▸ Create: from file, from images,
from clipboard, multiple/separate, blank; `create.*` commands) — verified, not added:
image→A4 PDF, blank + styled Arabic (28pt bold gold, right) + English (Times italic
blue) + mixed paragraph + image on one page, rendered and read visually; .txt→PDF in
both languages (Arabic after fix 3).

## Test suites run
- `cargo test -p pdfcraft-edit`: 856 passed, 1 ignored (+113 integration).
- `cargo test -p pdfcraft-create -p pdfcraft-fonts -p pdfcraft-export -p pdfcraft-epub`:
  all passed (124 + 114 + 173 + epub suites incl. `pdf_pages_to_arabic_epub`,
  `arabic_book_to_pdf_keeps_logical_text`).
- EPUB export has no automation tool (desktop-only `export.epub`); covered by the epub
  crate tests above, not by a real-file CLI run.
- `cargo fmt`/`clippy` could not run: rustfmt/clippy components are not installed for
  this toolchain. Code follows the surrounding style; parent should run them before merge.

## Known limitations (honest, not failures of this check)
- OCR: only English model present in this build (`ocr_status`: ocrs available, tesseract
  not installed); Arabic OCR needs tesseract + Arabic data on Sayed's machine — not
  tested here.
- Arabic comment *appearance* text still draws `?` for what standard fonts can't draw
  (annotation appearances shape Thai/Latin only); the comment text itself is stored
  correctly. Not fixed in this round.
- Create-from-text: a single word wider than the measure overflows its line instead of
  breaking (breaking would break Arabic joining); Greek/Cyrillic mixed into an Arabic
  document is refused (Helvetica side), while a purely Greek/Cyrillic document uses Inter.
- Header/footer/watermark Arabic uses the bundled Noto Naskh face regardless of the
  chosen standard face (same as Thai behaviour).

## Per-feature results (scripted, real AR/EN PDFs)

| Feature | Lang | Result | Evidence |
|---|---|---|---|
| convert PDF->DOCX | AR | PASS | 7850B probe=yes garble=no ::  ❦ اختبار القبول ❦ كانت يد محمد على المِقبض حين انتبه إلى الرجل الواقف بعيدًا. لم يكن ينظر إلى المبنى. كان ينظر إليه هو، ويسجل شيئًا على لوح صغير. شد محمد المِق |
| convert PDF->XLSX | AR | PASS | 6189B probe=yes garble=no ::  ❦ اختبار القبول❦ كانت يد محمد على المِقبض حين انتبه إلى الرجل الواقف بعيدًا. لم يكن ينظر إلى المبنى. كان ينظر إليه هو، ويسجل شيئًا على لوح صغير. شد محمد المِقب |
| convert PDF->PPTX | AR | PASS | 11416B probe=yes garble=no ::  ❦ اختبار القبول ❦ كانت يد محمد على المِقبض حين انتبه إلى الرجل الواقف بعيدًا. لم يكن ينظر إلى المبنى. كان ينظر إليه هو، ويسجل شيئًا على لوح صغير. شد محمد المِق |
| convert PDF->HTML rich | AR | PASS | 7271B :: <!DOCTYPE html> <html> <head> <meta charset="utf-8"> <title>حين تكذب الأشياء</title> <style>body{width:595pt;max-width:96vw;margin:0 auto;padding:59pt 51pt 59pt 51pt;box-sizing:bor |
| convert PDF->RTF | AR | PASS | 17537B :: حينتكذبالأشياء❦اختبارالقبول❦كانتيدمحمدعلىالمِقبضحينانتبهإلىالرجلالواقفبعيدًالميكنينظرإلىالمبنىكانينظرإليههو،ويسجلشيئًاعلىلوحصغيرشدمحمدالمِقبضالمعدنيالطويلنحوهلميتحركالبابشدّبقوةأكب |
| convert PDF->Markdown | AR | PASS | 4212B :: ❦ **اختبار القبول**❦ كانت يد محمد على المِقبض حين انتبه إلى الرجل الواقف بعيدًا. لم يكن ينظر إلى المبنى. كان ينظر إليه هو، ويسجل شيئًا على لوح صغير. شد محمد المِقبض المعدني الطويل  |
| convert PDF->TXT | AR | PASS | 4123B :: ❦ اختبار القبول ❦ كانت يد محمد على المِقبض حين انتبه إلى الرجل الواقف بعيدًا. لم يكن ينظر إلى المبنى. كان ينظر إليه هو، ويسجل شيئًا على لوح صغير. شد محمد المِقبض المعدني الطويل نحو |
| convert PDF->HTML simple | AR | PASS | 3104 chars |
| convert PDF->page images (PNG) | AR | PASS | ['ar_page_1.png'] |
| extract embedded images | AR | PASS | 0 embedded images extracted [] |
| find text + word count | AR | PASS | [[{"complete": true, "count": 6, "matches": [{"page": 1, "rects": [[415.3525085449219, 126.44837188720703, 451.0050048828125, 141.21702575683594]], "text": "المِقبض"}, {"page": 1, "rects": [[460.2222595214844, 195.4467315673828, 495.8747253417969, 210.2153778076172]], "text": "المِقبض"}, {"page": 1, |
| edit: paragraph reads in logical order | AR | PASS | كانت يد محمد على المِقبض حين انتبه إلى الرجل الواقف بعيدًا. |
| edit paragraph text + save/reopen | AR | PASS | new word in reopened text=yes :: ❦ اختبار القبول ❦ كانت يد سيد على المِقبض حين انتبه إلى الرجل الواقف بعيدًا. لم يكن ينظر إلى المبنى. كان ينظر إليه هو، ويسجل شيئًا على لوح صغير. شد محمد المِقبض المعدني الطويل نحوه. لم يتحرك الباب. شد |
| find & replace all | AR | PASS | [{"changed": true, "dirty": true, "doc": 1, "editable": true, "encrypted": false, "name": "ar.pdf", "pages": [1, 2], "path": "/tmp/raff-ar-en/in/ar.pdf", "read_only_reason": null, "redo": null, "refus |
| add text (size/bold/color/font/align) | AR | PASS | in reopened=yes |
| rotate page 90 | AR | PASS | saved, 3 pages |
| delete page | AR | PASS | 3->2 pages |
| duplicate + insert blank + move page | AR | PASS | 3->5 pages |
| extract pages 1,3 | AR | PASS | 2 pages |
| split every page | AR | PASS | ['ar-part1.pdf', 'ar-part2.pdf', 'ar-part3.pdf'] |
| compress (reduce file size) | AR | PASS | written=True 85715B vs 194913B; [{"bytes_after": 85715, "bytes_before": 194913, "images_refused": 0, "merged_objects": 2, "path": "/tmp/raff-ar-en/out/ar-doc_reduce.pdf", "written": true}] |
| optimize | AR | PASS | written=True 85715B vs 194913B; [{"alternate_images": 0, "bytes_after": 85715, "bytes_before": 194913, "discarded": [], "external_bookmarks": 0, "external_links": 0, "form_actions": 0, "fragments_merged": 0, "image_bytes_after": 0,  |
| password protect + reopen with password | AR | PASS | encrypted=True pages=3 text-without-pw-len=0 |
| remove password (owner) | AR | PASS | encrypted=False |
| add comment + bookmark | AR | PASS | annotations=1 bookmarks=1 |
| watermark + header/footer | AR | PASS | watermark text in extract=True |
| add + fill form field | AR | PASS | fields=1 |
| redact word (search-based) | AR | PASS | word still in text=False |
| render page to PNG | AR | PASS | rendered page 1 at 72 dpi: 595×842 px in 11 ms  |
| convert PDF->DOCX | EN | PASS | 8258B probe=yes garble=no ::  CHAPTER ONE THE PSYCHOPATHOLOGY OF EVERYDAY THINGS If I were placed in the cockpit of a modern jet airliner, my inability to perform well would neither surpris |
| convert PDF->XLSX | EN | PASS | 6925B probe=yes garble=no ::  CHAPTER ONE THE PSYCHOPATHOLOGY OF EVERYDAY THINGS If I were placed in the cockpit of a modern jet airliner, my inability to perform well would neither surpris |
| convert PDF->PPTX | EN | PASS | 20003B probe=yes garble=no ::  CHAPTER ONE THE PSYCHOPATHOLOGY OF EVERYDAY THINGS If I were placed in the cockpit of a modern jet airliner, my inability to perform well would neither surpris |
| convert PDF->HTML rich | EN | PASS | 17163B :: <!DOCTYPE html> <html> <head> <meta charset="utf-8"> <title>The Design of Everyday Things</title> <style>body{width:396pt;max-width:96vw;margin:0 auto;padding:72pt 72pt 72pt 72pt;b |
| convert PDF->RTF | EN | PASS | 23555B :: {\rtf1\ansi\ansicpg1252\deff0\deflang1033\uc1 {\fonttbl{\f0\fswiss\fcharset0 Helvetica;}{\f1\fswiss\fcharset0 Palatino LTStd;}{\f2\fswiss\fcharset0 Serifa Std;}} {\colortbl;\red255 |
| convert PDF->Markdown | EN | PASS | 6076B :: **CHAPTER ONE** ## THE PSYCHOPATHOLOGY OF EVERYDAY THINGS If I were placed in the cockpit of a modern jet airliner, my inability to perform well would neither surprise nor bother m |
| convert PDF->TXT | EN | PASS | 5830B :: CHAPTER ONE THE PSYCHOPATHOLOGY OF EVERYDAY THINGS If I were placed in the cockpit of a modern jet airliner, my inability to perform well would neither surprise nor bother me. But  |
| convert PDF->HTML simple | EN | PASS | 16506 chars |
| convert PDF->page images (PNG) | EN | PASS | ['en_page_1.png'] |
| extract embedded images | EN | PASS | 2 embedded images extracted ['en_Page_2_Image_2.jpg', 'en_Page_1_Image_1.jpg'] |
| find text + word count | EN | PASS | [[{"complete": true, "count": 22, "matches": [{"page": 1, "rects": [[324.0538635253906, 271.5929870605469, 351.0178527832031, 282.0929870605469]], "text": "doors"}, {"page": 1, "rects": [[306.99029541015625, 285.5895080566406, 335.1744079589844, 296.0895080566406]], "text": "Doors"}, {"page": 1, "re |
| edit: paragraph reads in logical order | EN | PASS | If I were placed in the cockpit of a modern jet airliner,  my inability to perform well would neither surprise nor  bother me. But why should I have trouble wit |
| edit paragraph text + save/reopen | EN | PASS | new word in reopened text=yes :: CHAPTER ONE THE PSYCHOPATHOLOGY OF EVERYDAY THINGS If I were placed in the cockpit of a modern jet airliner, my inability to perform well would neither surprise nor bother me. But why should I have tr |
| find & replace all | EN | PASS | [{"changed": true, "dirty": true, "doc": 1, "editable": true, "encrypted": false, "name": "en.pdf", "pages": [1, 2, 3], "path": "/tmp/raff-ar-en/in/en.pdf", "read_only_reason": null, "redo": null, "re |
| add text (size/bold/color/font/align) | EN | PASS | in reopened=yes |
| rotate page 90 | EN | PASS | saved, 3 pages |
| delete page | EN | PASS | 3->2 pages |
| duplicate + insert blank + move page | EN | PASS | 3->5 pages |
| extract pages 1,3 | EN | PASS | 2 pages |
| split every page | EN | PASS | ['en-part1.pdf', 'en-part2.pdf', 'en-part3.pdf'] |
| compress (reduce file size) | EN | PASS | written=True 64099B vs 65400B; [{"bytes_after": 64099, "bytes_before": 65400, "images_refused": 0, "merged_objects": 0, "path": "/tmp/raff-ar-en/out/en-doc_reduce.pdf", "written": true}] |
| optimize | EN | PASS | written=True 64099B vs 65400B; [{"alternate_images": 0, "bytes_after": 64099, "bytes_before": 65400, "discarded": [], "external_bookmarks": 0, "external_links": 0, "form_actions": 0, "fragments_merged": 0, "image_bytes_after": 6181 |
| password protect + reopen with password | EN | PASS | encrypted=True pages=3 text-without-pw-len=0 |
| remove password (owner) | EN | PASS | encrypted=False |
| add comment + bookmark | EN | PASS | annotations=1 bookmarks=2 |
| watermark + header/footer | EN | PASS | watermark text in extract=True |
| add + fill form field | EN | PASS | fields=1 |
| redact word (search-based) | EN | PASS | word still in text=False |
| render page to PNG | EN | PASS | rendered page 1 at 72 dpi: 396×594 px in 11 ms  |
| merge Arabic + English PDFs | AR+EN | PASS | pages=6 ar=True en=True |
| create PDF from image (A4 sheet) | AR | PASS | pages=1 size=[595.280029296875, 841.8900146484375] |
| create PDF from image (A4 sheet) | EN | PASS | pages=1 size=[595.280029296875, 841.8900146484375] |
| create blank PDF + styled AR/EN text + image | AR+EN | PASS | ar=True en=True :: عنوان عربي كبير English heading in Times italic فقرة عربية عادية فيها أرقام ١٢٣ وكلمة English داخلها. |
| create PDF from .txt file | EN | PASS | probe in text=True |
| create PDF from .txt file | AR | PASS | probe in text=True |
