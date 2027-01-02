//! Home: Raff library first (sidebar, continue reading, cover grid); PDF tools live in the
//! Tools view. Black Minimal design (DESIGN.md).

use std::collections::HashMap;

use crate::{PdfCraftApp, panels::human_size};

pub mod folders_ui;
/// A button that visibly reacts: hover lightens, press darkens/shrinks label, pointer cursor.
pub(crate) fn interactive_button(ui:&mut egui::Ui,label:&str,size:egui::Vec2,fill:egui::Color32,text_color:egui::Color32,border:Option<egui::Color32>,primary:bool)->egui::Response{
 let (rect,resp)=ui.allocate_exact_size(size,egui::Sense::click());
 let resp=resp.on_hover_cursor(egui::CursorIcon::PointingHand);
 if resp.hovered() {
     // The framework cursor system overrides egui after the pass; ask it too.
     ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
     craft::ui::runtime::cursor::request(ui.ctx(), craft::behavior::Cursor::System(craft::behavior::CursorIcon::PointingHand), craft::behavior::CursorPriority::Hover);
 }
 let t=ui.ctx().animate_bool(resp.id.with("hover"),resp.hovered()||resp.is_pointer_button_down_on());
 let lerp=|a:egui::Color32,b:egui::Color32| egui::Color32::from_rgb((a.r() as f32+(b.r() as f32-a.r() as f32)*t) as u8,(a.g() as f32+(b.g() as f32-a.g() as f32)*t) as u8,(a.b() as f32+(b.b() as f32-a.b() as f32)*t) as u8);
 // Hover/press from the resolved tokens: the old fixed dark hover painted a
 // near-black button in light mode (Sayed, 30 Dec 2026).
 let tok=crate::theme::Tokens::get(ui.ctx());
 let hover=if primary{fill.lerp_to_gamma(tok.text,0.18)}else{tok.hover};
 let mut bg=lerp(fill,hover);
 if resp.is_pointer_button_down_on(){bg=bg.lerp_to_gamma(tok.text,0.25);}
 let painter=ui.painter();
 painter.rect_filled(rect,11.0,bg);
 if let Some(b)=border{painter.rect_stroke(rect,11.0,egui::Stroke::new(if resp.hovered(){1.5}else{1.0},if resp.hovered()&&primary{b}else{b}),egui::StrokeKind::Inside);}
 let font=if resp.is_pointer_button_down_on(){14.0}else{15.0};
 painter.text(rect.center(),egui::Align2::CENTER_CENTER,label,egui::FontId::proportional(font),text_color);
 resp
}

pub mod epub_ui;
pub mod local;
pub mod library_ui;

/// Draw Home and dispatch what it asked for.
pub fn show(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    if ui.is_sizing_pass() {
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        app.refresh_pinned(ui.input(|i| i.time));
        app.schedule_pinned_rescan(ui.ctx());
    }
    app.library_ctx = Some(ui.ctx().clone());
    app.library_start();
    // Open views first, at the page reached now: `last_views` alone is only written when a
    // tab closes or settings save, so the hero lagged at page 1 while reading (27 Dec 2026).
    let views_now = app.last_views_to_save();
    let progress: HashMap<String, f32> = {
        let lib = app.library.borrow();
        lib.books
            .iter()
            .filter(|b| b.pages > 0)
            .filter_map(|b| {
                if b.epub {
                    let meta = lib.meta.get(&b.path)?;
                    (meta.epub_last_opened > 0).then(|| (b.path.clone(), ((meta.epub_chapter + 1) as f32 / b.pages as f32).clamp(0.0, 1.0)))
                } else {
                    views_now.iter().find(|v| v.path == b.path).map(|v| (b.path.clone(), (v.page + 1) as f32 / b.pages as f32))
                }
            })
            .collect()
    };
    let reading_order: Vec<(String, usize)> = {
        let lib = app.library.borrow();
        let mut epub: Vec<(i64, String, usize)> = lib
            .books
            .iter()
            .filter(|b| b.epub)
            .filter_map(|b| lib.meta.get(&b.path).filter(|m| m.epub_last_opened > 0).map(|m| (m.epub_last_opened, b.path.clone(), m.epub_chapter)))
            .collect();
        epub.sort_by(|a, b| b.0.cmp(&a.0));
        let mut order: Vec<(String, usize)> = epub.into_iter().map(|(_, p, c)| (p, c)).collect();
        let seen: std::collections::HashSet<String> = order.iter().map(|(p, _)| p.clone()).collect();
        order.extend(views_now.iter().filter(|v| !seen.contains(&v.path)).map(|v| (v.path.clone(), v.page)));
        order
    };
    let data = library_ui::HomeData {
        recent: app
            .recent
            .iter()
            .take(app.recent_limit.max(1))
            .map(|r| {
                let pages = crate::i18n::trn(crate::i18n::current(), r.pages as u64, "{n} page", "{n} pages");
                (r.name.clone(), r.path.clone(), format!("{pages} · {}", human_size(r.size)))
            })
            .collect(),
        pinned_tools: app.pinned_tools.iter().filter_map(|id| pdfcraft_engine::catalog::group(id).map(|g| g.id)).collect(),
        folders: app
            .pinned
            .folders
            .iter()
            .map(|f| {
                let files = app
                    .pinned
                    .listing(f)
                    .map(|l| l.files.iter().map(|x| (x.name.clone(), x.path.clone())).collect())
                    .unwrap_or_default();
                (f.clone(), files)
            })
            .collect(),
        reading_order,
        dark: match app.theme_preference {
            craft::theme::ModeChoice::Light => false,
            craft::theme::ModeChoice::Dark => true,
            _ => craft::ui::runtime::env::system_appearance(ui.ctx()).appearance.mode != Some(craft::theme::Mode::Light),
        },
    };
    let library = app.library.clone();
    let mut asked = Vec::new();
    library_ui::show(&mut library.borrow_mut(), ui, &progress, &data, &mut asked);
    for ask in asked {
        match ask {
            library_ui::LibAsked::ChooseFolder => app.library_choose_folder(),
            library_ui::LibAsked::ImportBooks => app.library_import_books(),
            library_ui::LibAsked::Open(path) => app.open_recent(&path),
            library_ui::LibAsked::OpenEpub(path) => {
                if let Err(e) = app.open_epub_path(&path) {
                    app.notify_fmt("Couldn't open {name}: {e}", &[("name", &path), ("e", &e)]);
                }
            }
            library_ui::LibAsked::SelectTool(id) => {
                if app.views.is_empty() {
                    // No document: the tool's detail panel fills the main area (drawn
                    // below), with Back returning to the Tools view.
                    app.library.borrow_mut().tool_detail = Some(id);
                    app.select_tool(ui.ctx(), id);
                } else {
                    // A document tab exists: show it with the tool panel beside the page,
                    // not squeezed next to the library sidebar on Home.
                    if app.active.is_none() {
                        app.active = Some(app.views.len() - 1);
                    }
                    app.library.borrow_mut().show_settings = false;
                    app.select_tool(ui.ctx(), id);
                }
            }
            library_ui::LibAsked::UnpinTool(id) => app.unpin_tool(id),
            library_ui::LibAsked::PinTools => app.open_pin_tools(),
            library_ui::LibAsked::OpenFile => app.open_dialog(),
            library_ui::LibAsked::PinFolder => app.pin_folder_dialog(),
            library_ui::LibAsked::UnpinFolder(path) => app.unpin_folder(&path),
            library_ui::LibAsked::Settings => app.open_preferences(),
            library_ui::LibAsked::SearchDevice => app.library_search_device(),
            library_ui::LibAsked::OpenAt { path, reader, page } => {
                if reader {
                    match app.open_epub_path(&path) {
                        Ok(()) => {
                            if let Some(open) = &mut app.epub_reader {
                                open.chapter = page.min(open.book.chapters.len().saturating_sub(1));
                                open.scroll = 0.0;
                            }
                        }
                        Err(e) => app.notify_fmt("Couldn't open {name}: {e}", &[("name", &path), ("e", &e)]),
                    }
                } else {
                    app.library.borrow_mut().pending_jump = Some((path.clone(), page));
                    app.open_recent(&path);
                }
            }
        }
    }
    // Settings / tool detail fill the main content area the sidebar layout reserved.
    let (show_settings, tool_detail, main_rect) = {
        let lib = app.library.borrow();
        (lib.show_settings, lib.tool_detail, lib.main_rect)
    };
    if !show_settings {
        // Leaving Settings closes its session: an open preferences state counts as a
        // modal and would block opening books from the library (27 Dec 2026).
        app.preferences = None;
    }
    if let Some(rect) = main_rect.filter(|_| show_settings || tool_detail.is_some()) {
        ui.painter().rect_filled(rect.expand2(egui::vec2(32.0, 24.0)), 0.0, if data.dark { egui::Color32::from_rgb(0x0D, 0x0D, 0x0D) } else { egui::Color32::from_rgb(0xF4, 0xF2, 0xEC) });
        let mut main = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::top_down(if crate::i18n::current().rtl() { egui::Align::Max } else { egui::Align::Min }))
                .id_salt("raff-main-page"),
        );
        main.set_clip_rect(main.clip_rect().intersect(rect.expand2(egui::vec2(32.0, 24.0))));
        if show_settings {
            let page = {
                let lib = app.library.borrow();
                if lib.settings_page.is_empty() { "general".to_string() } else { lib.settings_page.clone() }
            };
            let title = match page.as_str() {
                "library-folder" => "Library Folder",
                "appearance" => "Appearance",
                "documents" => "Documents and View",
                "comment" => "Comments",
                "fill" => "Fill and Sign",
                "javascript" => "JavaScript",
                "integrations" => "AI Integrations",
                "about" => "About",
                _ => "General and Interface",
            };
            main.label(egui::RichText::new(crate::i18n::t(title)).size(28.0).strong().color(if data.dark { egui::Color32::from_rgb(0xF0,0xEE,0xE8) } else { egui::Color32::from_rgb(0x25,0x27,0x20) }));
            main.add_space(16.0);
            // Settings content scrolls (General is taller than the window; Sayed, 28 Dec 2026).
            egui::ScrollArea::vertical().id_salt(("raff-settings-scroll", page.clone())).auto_shrink([false, false]).show(&mut main, |main| {
            let show_folder = page.as_str() == "library-folder";
            if show_folder {
            // Library folder lives only in its own Settings tab (Sayed, 28 Dec 2026).
            let folder = app.library.borrow().folder.clone();
            let card_w = main.available_width();
            egui::Frame::new()
                .fill(if data.dark { egui::Color32::from_rgb(0x17,0x17,0x17) } else { egui::Color32::from_rgb(0xFF,0xFE,0xFA) })
                .stroke(egui::Stroke::new(1.0, if data.dark { egui::Color32::from_rgb(0x29,0x29,0x29) } else { egui::Color32::from_rgb(0xDE,0xDC,0xD3) }))
                .corner_radius(12.0)
                .inner_margin(egui::Margin::same(18))
                .show(main, |ui| {
                    ui.set_min_width(card_w - 36.0);
                    ui.label(egui::RichText::new(crate::i18n::t("Library folder")).size(16.0).strong());
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(folder.clone().unwrap_or_else(|| crate::i18n::t("No folder chosen yet").to_string()))
                            .size(13.0)
                            .color(egui::Color32::from_rgb(0xA0, 0x9F, 0x98)),
                    );
                    ui.add_space(14.0);
                    ui.with_layout(if crate::i18n::current().rtl() { egui::Layout::right_to_left(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Min) }, |ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        let (accent, accent_text, card, border) = if data.dark {
                            (egui::Color32::from_rgb(0x87,0x96,0x6A), egui::Color32::from_rgb(0x0D,0x0D,0x0D), egui::Color32::from_rgb(0x17,0x17,0x17), egui::Color32::from_rgb(0x29,0x29,0x29))
                        } else {
                            (egui::Color32::from_rgb(0x65,0x73,0x4F), egui::Color32::from_rgb(0xFF,0xFE,0xFA), egui::Color32::from_rgb(0xFF,0xFF,0xFF), egui::Color32::from_rgb(0xDE,0xDC,0xD3))
                        };
                        // interactive_button centres its label in the rect (egui::Button
                        // with min_size left the label at the top) and shows the hand.
                        if interactive_button(ui, crate::i18n::t("Change folder"), egui::vec2(190.0,46.0), accent, accent_text, None, true).clicked() {
                            app.library_choose_folder();
                        }
                        if interactive_button(ui, crate::i18n::t("Search whole device"), egui::vec2(210.0,46.0), card, if data.dark {egui::Color32::from_rgb(0xF0,0xEE,0xE8)} else {egui::Color32::from_rgb(0x25,0x27,0x20)}, Some(border), false).clicked() {
                            app.library.borrow_mut().show_settings = false;
                            app.library_search_device();
                        }
                        if folder.is_some() {
                            if interactive_button(ui, crate::i18n::t("Rescan"), egui::vec2(150.0,46.0), card, if data.dark {egui::Color32::from_rgb(0xF0,0xEE,0xE8)} else {egui::Color32::from_rgb(0x25,0x27,0x20)}, Some(border), false).clicked() {
                                app.library_rescan();
                            }
                            if interactive_button(ui, crate::i18n::t("Remove folder"), egui::vec2(190.0,46.0), card, if data.dark {egui::Color32::from_rgb(0xF0,0xEE,0xE8)} else {egui::Color32::from_rgb(0x25,0x27,0x20)}, Some(border), false).clicked() {
                                app.library_clear_folder();
                            }
                        }
                    });
                });
            main.add_space(20.0);
            }
            if page == "about" {
                let mut check_updates = false;
                let mut report_problem = false;
                egui::Frame::new().fill(if data.dark { egui::Color32::from_rgb(0x17,0x17,0x17) } else { egui::Color32::from_rgb(0xFF,0xFE,0xFA) })
                    .stroke(egui::Stroke::new(1.0, if data.dark { egui::Color32::from_rgb(0x29,0x29,0x29) } else { egui::Color32::from_rgb(0xDE,0xDC,0xD3) }))
                    .corner_radius(12.0).inner_margin(egui::Margin::same(24)).show(main, |ui| {
                        ui.label(egui::RichText::new("Raff").size(24.0).strong());
                        ui.add_space(8.0);
                        ui.label(crate::i18n::t("Raff is a personal ebook library and PDF reader/editor for Linux: one folder of books as a cover grid, with tags, favorites, reading status and progress that resumes where you left off."));
                        ui.add_space(8.0);
                        ui.label(crate::i18n::t("Added in Raff: the library home (Continue Reading, Recently Added, Favorites), book tags and status, highlights and notes with Markdown export, and the Raff design system."));
                        ui.add_space(8.0);
                        ui.label(crate::i18n::t("By Sayed Elghanam."));
                        ui.label(crate::i18n::t("Raff is a fork of PdfCraft."));
                        ui.add_space(12.0);
                        let (accent, accent_text, card, border) = if data.dark {
                            (egui::Color32::from_rgb(0x87,0x96,0x6A), egui::Color32::from_rgb(0x0D,0x0D,0x0D), egui::Color32::from_rgb(0x1E,0x1E,0x1E), egui::Color32::from_rgb(0x29,0x29,0x29))
                        } else {
                            (egui::Color32::from_rgb(0x65,0x73,0x4F), egui::Color32::from_rgb(0xFF,0xFE,0xFA), egui::Color32::from_rgb(0xFF,0xFF,0xFF), egui::Color32::from_rgb(0xDE,0xDC,0xD3))
                        };
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            ui.label(egui::RichText::new(format!("Raff {}", pdfcraft_engine::build_info::version())).size(15.0).strong());
                            if interactive_button(ui, crate::i18n::t("Copy version info"), egui::vec2(180.0,44.0), card, if data.dark {egui::Color32::from_rgb(0xF0,0xEE,0xE8)} else {egui::Color32::from_rgb(0x25,0x27,0x20)}, Some(border), false).clicked() {
                                // Full build string: version, commit, date, OS, renderer.
                                ui.ctx().copy_text(pdfcraft_engine::build_info::about_text_here(
                                    app.build_version.as_deref(), app.build_commit.as_deref(),
                                    app.build_date.as_deref(), app.renderer.as_deref()));
                            }
                        });
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            if interactive_button(ui, crate::i18n::t("Open GitHub"), egui::vec2(190.0,52.0), card, if data.dark {egui::Color32::from_rgb(0xF0,0xEE,0xE8)} else {egui::Color32::from_rgb(0x25,0x27,0x20)}, Some(border), false).clicked() {
                                ui.ctx().open_url(egui::OpenUrl::new_tab("https://github.com/sayedyman/RAFF"));
                            }
                            if interactive_button(ui, crate::i18n::t("Open Portfolio"), egui::vec2(200.0,52.0), card, if data.dark {egui::Color32::from_rgb(0xF0,0xEE,0xE8)} else {egui::Color32::from_rgb(0x25,0x27,0x20)}, Some(border), false).clicked() {
                                ui.ctx().open_url(egui::OpenUrl::new_tab("https://sayedportfolio.online"));
                            }
                            if interactive_button(ui, crate::i18n::t("Check for updates"), egui::vec2(220.0,52.0), accent, accent_text, None, true).clicked() {
                                check_updates = true;
                            }
                        });
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if interactive_button(ui, crate::i18n::t("Report a problem"), egui::vec2(220.0,52.0), card, if data.dark {egui::Color32::from_rgb(0xF0,0xEE,0xE8)} else {egui::Color32::from_rgb(0x25,0x27,0x20)}, Some(border), false).clicked() {
                                report_problem = true;
                            }
                        });
                    });
                if check_updates {
                    app.check_for_updates();
                }
                if report_problem {
                    app.report_problem(ui.ctx());
                }
            } else if page != "library-folder" {
                app.show_preferences_page(main, &page);
            }
            main.add_space(24.0);
            });
        } else if let Some(id) = tool_detail {
            if main.button(format!("‹ {}", crate::i18n::t("All tools"))).clicked() {
                app.library.borrow_mut().tool_detail = None;
            }
            main.add_space(12.0);
            if let Some(g) = pdfcraft_engine::catalog::group(id) {
                main.label(egui::RichText::new(crate::i18n::t(g.label)).size(24.0).strong());
                main.add_space(12.0);
            }
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut main, |ui| {
                crate::panels::left_panel(app, ui);
            });
        }
    }
}
