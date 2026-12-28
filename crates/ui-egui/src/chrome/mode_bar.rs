//! The top slot: the menus, the mode strip, the document buttons and the command search.

use craft::behavior::IconId;
use craft::keymap::CommandRef;
use craft::ui::bars::{Bar, BarKind};
use craft::ui::buttons::{CommandSearch, IconButton};
use craft::ui::contract::{Bind, Pad, Props as _, Show as _, ShowContainer as _};
use craft::ui::layout_components::Row;
use craft::ui::menu::{HelpEntry, SearchIndex, SearchWords, Synonyms};
use craft::ui::patterns::panels::CommandPalette;
use craft::ui::runtime::env::Env;

use pdfcraft_engine::catalog::{Availability, TOOL_GROUPS};

use crate::{Mode, PdfCraftApp};

/// The modes the strip offers. Read is a View command, not a tab.
const MODES: [(Mode, &str); 4] = [(Mode::AllTools, "All tools"), (Mode::Edit, "Edit"), (Mode::Convert, "Convert"), (Mode::Sign, "E-Sign")];


/// Draw the menus, the mode strip and the buttons after it, then the command palette over them.
/// The File/Edit/View/Sign/Window/Help menus in their own bar above the tool tabs
/// (Sayed, 27 Dec 2026: the two must not share a place).
pub(super) fn show_menus(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    Row::new().pad(Pad::Control).show(ui, |ui, _| app.menu_bar_ui(ui));
}

pub(super) fn show(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let hidden = app.hidden_interface();
    ui.add_space(12.0);
    Row::new().fill().show(ui, |ui, _| {
        // Production replaces the search field with its icon when the field cannot keep its minimum width.
        let compact_search = ui.available_width() < 140.0 + 116.0;
        // Below room for the current mode, the search icon and the three document buttons, the buttons give way
        // (their commands stay in the menus and on their shortcuts) so the search never lands on the strip.
        let document_buttons = ui.available_width() >= 200.0;
        // A tab shows its tools panel. With the panel closed, no tab is selected, so the
        // framework can select the same workspace again by pointer, keyboard, or accessibility.
        let shown = MODES.iter().position(|(mode, _)| app.left_open() && *mode == app.mode);
        Bar::new(tl!("Modes"), BarKind::Tool)
            .trailing(|ui, _| {
                if hidden.toolbar {
                    return;
                }
                if compact_search {
                    IconButton::command(IconId::new("search"), "view.palette").label(tl!("Find tools and commands")).show(ui);
                } else {
                    CommandSearch::new("view.palette", tl!("Find tools and commands")).show(ui);
                }
                // Production puts the search first and the document buttons at the right edge.
                if document_buttons {
                    IconButton::command(IconId::new("info"), "file.properties").show(ui);
                    IconButton::command(IconId::new("save"), "file.save").show(ui);
                    IconButton::command(IconId::new("printer"), "print.dialog").show(ui);
                }
            })
            .show(ui, |ui, _| {
                if hidden.toolbar {
                    return;
                }
                // Stitch reader header: File/Edit/View/Sign/Window/Help, divider, then
                // All tools/Edit/Convert/E-Sign lime-dark pills, one row with breathing space.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.style_mut().spacing.button_padding = egui::vec2(14.0, 9.0);
                    if app.native_menu.is_none() {
                        app.menu_bar_ui(ui);
                        ui.add_space(8.0);
                        let (div, _) = ui.allocate_exact_size(egui::vec2(1.0, 24.0), egui::Sense::hover());
                        ui.painter().line_segment([div.center_top(), div.center_bottom()],
                            egui::Stroke::new(1.5, egui::Color32::from_rgb(0x4A, 0x51, 0x3E)));
                        ui.add_space(8.0);
                    }
                    for (i, (mode, label)) in MODES.iter().enumerate() {
                        let active = shown == Some(i);
                        // No per-button style mutation: changing hovered fills inside the
                        // loop made the whole strip flicker on hover with a menu open.
                        let dark = ui.visuals().dark_mode;
                        let color = if active { if dark { egui::Color32::from_rgb(0xF0,0xEE,0xE8) } else { egui::Color32::from_rgb(0x25,0x27,0x20) } }
                            else if dark { egui::Color32::from_rgb(0xA0,0x9F,0x98) } else { egui::Color32::from_rgb(0x77,0x77,0x6F) };
                        let fill = if active { if dark { egui::Color32::from_rgb(0x1E,0x1E,0x1E) } else { egui::Color32::from_rgb(0xE9,0xE6,0xDC) } } else { egui::Color32::TRANSPARENT };
                        let btn = egui::Button::new(egui::RichText::new(tl!(*label)).size(13.0).color(color))
                            .fill(fill)
                            .stroke(if active { egui::Stroke::new(1.5, if dark { egui::Color32::from_rgb(0x87,0x96,0x6A) } else { egui::Color32::from_rgb(0x65,0x73,0x4F) }) } else { egui::Stroke::NONE }).corner_radius(999.0)
                            .min_size(egui::vec2(0.0, 34.0));
                        if ui.add(btn).clicked() {
                            app.switch_mode(ui.ctx(), *mode, true);
                        }
                    }
                });
            });
    });
    ui.add_space(12.0);
    ui.separator();
    if app.palette_open {
        let ctx = ui.ctx().clone();
        let entries = palette_entries(app, &ctx);
        let env = Env::of(ui);
        let view = env.view();
        let index = SearchIndex::new(&view, &entries, &Synonyms::of(&view.words::<SearchWords>()));
        CommandPalette::new(tl!("Find tools and commands"), &entries, &index, Bind::bound(&mut app.palette_open)).show(ui);
    }
}

/// What the palette searches: the menus' commands, each ready tool group, and the catalogue items
/// that are not commands of their own.
fn palette_entries(app: &PdfCraftApp, ctx: &egui::Context) -> Vec<HelpEntry> {
    let mut entries = app.menu_bar(ctx).help_entries(crate::menus::shell_target(ctx), &crate::menus::layout_options());
    for group in TOOL_GROUPS {
        if group.availability == Availability::Ready {
            let select = CommandRef::with_params("tool.group", serde_json::json!({ "group": group.id }));
            entries.push(HelpEntry::new(select, tl!(group.label)).with_path([tl!("Tool")]));
        }
        for section in group.sections {
            for item in section.items {
                if item.availability == Availability::Ready && pdfcraft_engine::commands::command(item.command).is_none() {
                    entries.push(HelpEntry::new(item.command, tl!(item.label)).with_path([tl!(group.label)]));
                }
            }
        }
    }
    entries
}
