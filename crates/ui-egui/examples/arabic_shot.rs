//! Temporary reproduction: open a PDF, open the paragraph containing a needle, type, screenshot.
//! usage: arabic_shot <out.png> <file.pdf> <needle> <typed>
use egui_kittest::Harness;
use pdfcraft_ui_egui::PdfCraftApp;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (out, file, needle, typed) = (&args[0], &args[1], &args[2], &args[3]);
    let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
    let name = std::path::Path::new(file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 1000.0)).with_pixels_per_point(2.0).build_eframe(move |cc| {
        {
            use craft::host::target::ShellInfo;
            use craft::ui::InstallSpec;
            use craft::ui::shell::embed;
            use craft::window::system::NoWindows;
            let spec = InstallSpec::new(ShellInfo::default(), std::sync::Arc::new(NoWindows));
            embed::install(&cc.egui_ctx, spec, &pdfcraft_ui_egui::fonts::ui_fonts(pdfcraft_ui_egui::i18n::Lang::EN)).expect("runtime installs");
        }
        let mut app = PdfCraftApp::new(&cc.egui_ctx);
        app.set_option(&cc.egui_ctx, "language", "en").unwrap();
        app.open_bytes(&cc.egui_ctx, &name, None, bytes.clone()).unwrap();
        app
    });
    for _ in 0..40 { h.run_steps(2); std::thread::sleep(std::time::Duration::from_millis(50)); }
    let ctx = h.ctx.clone();
    assert!(h.state_mut().execute(&ctx, "edit.edit_text"), "edit_text command");
    h.run_steps(3);
    // Find the paragraph rect from the engine, click its centre.
    let (rect, page_w, page_h) = {
        let app = h.state();
        let id = app.views[0].id;
        let doc = app.session.get(id).unwrap();
        let blocks = doc.text_blocks(0);
        let b = blocks.iter().find(|b| b.editor_text.contains(needle.as_str())).expect("paragraph with needle");
        for f in doc.text_editor_fonts(0) { eprintln!("shape {:?}: {:?}", f.resource, pdfcraft_fonts::source_shaping::shape(&f.bytes, "محمد يكتب").map(|r| r.glyphs.len())); eprintln!("editor font resource {:?} face {:?} bytes {} choice_only {}", f.resource, f.face, f.bytes.len(), f.choice_only); }
        for f in doc.text_editor_fonts(0) { std::fs::write(format!("/tmp/raff-ar/font-{}.ttf", f.resource.replace("+","_").replace(" ","_")), &f.bytes).unwrap(); }
        for l in doc.text_lines(0).iter().filter(|l| l.text.contains(needle.as_str())) { eprintln!("line font {:?} base {:?}", l.font, l.base_font); }
        eprintln!("paragraph rect {:?} text {:?}", b.rect, b.editor_text);
        (b.rect, 594.96f64, 841.92f64)
    };
    let page = h.state().views[0].page_screen_rect(0).expect("page on screen");
    eprintln!("page screen rect {page:?}");
    let cx = page.left() + ((rect[0] + rect[2]) / 2.0 / page_w) as f32 * page.width();
    // rect is top-left-origin points (see text_paragraphs); page_screen_rect likewise.
    let cy = page.bottom() - ((rect[1] + rect[3]) / 2.0 / page_h) as f32 * page.height();
    let at = egui::pos2(cx, cy);
    eprintln!("click {at:?}");
    h.hover_at(at);
    h.run_steps(1);
    h.drag_at(at);
    h.run_steps(1);
    h.drop_at(at);
    for _ in 0..40 { h.run_steps(2); std::thread::sleep(std::time::Duration::from_millis(50)); }
    let ed = h.state().views[0].session.line_editor.clone().expect("editor opens");
    eprintln!("editor text {:?}", ed.text);
    if !typed.is_empty() { h.event(egui::Event::Text(typed.clone())); }
    h.run_steps(4);
    if std::env::var_os("RAFF_SHOT_DELETE").is_some() {
        for _ in 0..4 { h.event(egui::Event::Key { key: egui::Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }); h.run_steps(2); }
    }
    let ed = h.state().views[0].session.line_editor.clone().expect("editor still open");
    eprintln!("after typing editor text {:?}", ed.text);
    let image = h.render()?;
    image.save(out).map_err(|e| e.to_string())?;
    eprintln!("wrote {out}");
    Ok(())
}
