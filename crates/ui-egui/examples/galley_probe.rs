//! Temporary probe: layout Arabic with a given font file in epaint, print glyph order/positions.
use egui::epaint::text::{FontData, FontDefinitions, Fonts, TextOptions};
use egui::{Color32, FontFamily, FontId};

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let mut defs = FontDefinitions::empty();
    defs.font_data.insert("probe".to_owned(), FontData::from_owned(bytes).into());
    defs.families.insert(FontFamily::Proportional, vec!["probe".to_owned()]);
    let mut fonts = Fonts::new(TextOptions::default(), defs);
    let text = "نظر محمد بتوتر إلى الرجل";
    let galley = fonts.with_pixels_per_point(1.0).layout_no_wrap(text.to_owned(), FontId::new(20.0, FontFamily::Proportional), Color32::BLACK);
    for row in &galley.rows {
        for g in &row.glyphs {
            println!("{:?} U+{:04X} x={:.1} adv={:.1} level={}", g.chr, g.chr as u32, g.pos.x, g.advance_width, g.bidi_level);
        }
    }
    println!("size {:?}", galley.size());
}
