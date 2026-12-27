//! The Raff mark: two shelves of books, one leaning. Drawn from `assets/raff/raff-mark.svg`
//! through the framework's SVG source.

use craft::ui::contract::Show as _;
use craft::ui::display::{Picture, PictureSize};

const MARK: &[u8] = include_bytes!("../../../assets/raff/raff-mark.svg");

/// The square Raff mark at `size`.
pub(crate) fn mark(ui: &mut egui::Ui, size: PictureSize) {
    let _ = Picture::svg("Raff".to_string(), MARK).extent(size).show(ui);
}
