//! Raff design tokens and the egui visuals built from them. The framework draws
//! its own parts from its theme; every raw egui surface takes these tokens via
//! [`sync_egui`], which the app's UI pass runs before drawing. (This file was
//! orphaned from the module tree in the framework port, so its palette never
//! reached egui and light mode kept egui's dark default; font installation
//! lives in `fonts.rs` now.)

use egui::{Color32, CornerRadius, Stroke, Visuals};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum ThemeKind {
    #[default]
    Light,
    Dark,
}


#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub kind: ThemeKind,
    /// Title/tab strip.
    pub titlebar: Color32,
    /// Mode bar, panels.
    pub chrome: Color32,
    pub panel: Color32,
    /// Document area behind pages.
    pub pasteboard: Color32,
    pub card: Color32,
    pub border: Color32,
    pub divider: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub text_faint: Color32,
    pub icon: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub selected: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub accent_soft: Color32,
    pub field: Color32,
    pub badge_new: Color32,
    pub page_shadow: Color32,
    pub radius: u8,
}

impl Tokens {
    pub fn for_kind(kind: ThemeKind) -> Self {
        match kind {
            ThemeKind::Light => Self {
                kind,
                titlebar: Color32::from_rgb(0xEE, 0xEC, 0xE5),
                chrome: Color32::from_rgb(0xF4, 0xF2, 0xEC),
                panel: Color32::from_rgb(0xEE, 0xEC, 0xE5),
                pasteboard: Color32::from_rgb(0xF4, 0xF2, 0xEC),
                card: Color32::from_rgb(0xFF, 0xFE, 0xFA),
                border: Color32::from_rgb(0xDE, 0xDC, 0xD3),
                divider: Color32::from_rgb(0xDE, 0xDC, 0xD3),
                text: Color32::from_rgb(0x25, 0x27, 0x20),
                text_muted: Color32::from_rgb(0x77, 0x77, 0x6F),
                text_faint: Color32::from_rgb(0x99, 0x97, 0x8F),
                icon: Color32::from_rgb(0x25, 0x27, 0x20),
                hover: Color32::from_rgb(0xE9, 0xE6, 0xDC),
                pressed: Color32::from_rgb(0xE9, 0xE6, 0xDC),
                selected: Color32::from_rgb(0xE9, 0xE6, 0xDC),
                accent: Color32::from_rgb(0x65, 0x73, 0x4F),
                accent_text: Color32::from_rgb(0x65, 0x73, 0x4F),
                accent_soft: Color32::from_rgb(0xE9, 0xE6, 0xDC),
                field: Color32::from_rgb(0xFF, 0xFE, 0xFA),
                badge_new: Color32::from_rgb(0xB8, 0x75, 0x54),
                page_shadow: Color32::from_black_alpha(34),
                radius: 6,
            },
            ThemeKind::Dark => Self {
                kind,
                // Raff Black Minimal (DESIGN.md): black/charcoal, lime accent, no shadows.
                titlebar: Color32::from_rgb(0x10, 0x10, 0x10),
                chrome: Color32::from_rgb(0x10, 0x10, 0x10),
                panel: Color32::from_rgb(0x10, 0x10, 0x10),
                pasteboard: Color32::from_rgb(0x0D, 0x0D, 0x0D),
                card: Color32::from_rgb(0x17, 0x17, 0x17),
                border: Color32::from_rgb(0x29, 0x29, 0x29),
                divider: Color32::from_rgb(0x29, 0x29, 0x29),
                text: Color32::from_rgb(0xF0, 0xEE, 0xE8),
                text_muted: Color32::from_rgb(0xA0, 0x9F, 0x98),
                text_faint: Color32::from_rgb(0x6F, 0x6F, 0x69),
                icon: Color32::from_rgb(0xF0, 0xEE, 0xE8),
                hover: Color32::from_rgb(0x25, 0x25, 0x25),
                pressed: Color32::from_rgb(0x25, 0x25, 0x25),
                selected: Color32::from_rgb(0x1E, 0x1E, 0x1E),
                accent: Color32::from_rgb(0x87, 0x96, 0x6A),
                accent_text: Color32::from_rgb(0x87, 0x96, 0x6A),
                accent_soft: Color32::from_rgb(0x1E, 0x1E, 0x1E),
                field: Color32::from_rgb(0x17, 0x17, 0x17),
                badge_new: Color32::from_rgb(0xC0, 0x80, 0x60),
                page_shadow: Color32::TRANSPARENT,
                radius: 8,
            },
        }
    }

    /// Return the cached theme tokens, falling back to the light palette before the first apply.
    pub fn get(ctx: &egui::Context) -> Self {
        ctx.data(|d| d.get_temp::<Tokens>(egui::Id::unique("pdfcraft-theme"))).unwrap_or_else(|| Self::for_kind(ThemeKind::Light))
    }

    pub fn dark(&self) -> bool {
        self.kind == ThemeKind::Dark
    }
}

/// The egui visuals for `t`: every raw egui surface (dialogs, combo popups, settings
/// rows, the tab/home paint that reads `ui.visuals()`) takes the Raff palette of the
/// resolved mode, never egui's dark default.
pub fn visuals_for(t: &Tokens) -> Visuals {
    let mut v = if t.dark() { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = t.panel;
    v.window_fill = t.card;
    v.window_stroke = Stroke::new(1.0, t.border);
    v.extreme_bg_color = t.field;
    v.faint_bg_color = t.hover;
    v.code_bg_color = t.panel;
    v.selection.bg_fill = t.accent_soft;
    v.selection.stroke = Stroke::new(1.0, t.accent);
    v.hyperlink_color = t.accent_text;
    v.override_text_color = Some(t.text);
    v.weak_text_color = Some(t.text_muted);
    v.text_cursor.stroke = Stroke::new(2.0, t.accent);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_shadow = egui::Shadow::NONE; // Raff: no shadows (DESIGN.md)
    v.popup_shadow = egui::Shadow::NONE;
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(t.radius);
        w.fg_stroke.color = t.text;
        w.bg_stroke = Stroke::new(1.0, t.border);
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, t.divider);
    v.widgets.noninteractive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.noninteractive.bg_fill = t.panel;
    v.widgets.inactive.weak_bg_fill = t.card;
    v.widgets.inactive.bg_fill = t.field;
    v.widgets.hovered.weak_bg_fill = t.hover;
    v.widgets.hovered.bg_fill = t.hover;
    v.widgets.active.weak_bg_fill = t.pressed;
    v.widgets.active.bg_fill = t.pressed;
    // Stock buttons (menus, dialogs) use the same pointing hand as the custom chrome.
    v.interact_cursor = Some(egui::CursorIcon::PointingHand);
    v.widgets.open.weak_bg_fill = t.hover;
    v.widgets.open.bg_fill = t.hover;
    // Crisper text at 100–150 % scaling (#76): glyphs sit on whole pixels instead of being
    // rendered at quarter-pixel offsets, which egui notes blurs them. In the light theme, a mild
    // gamma darkens the antialiased edges of dark text (egui's default is linear, which reads thin
    // and grey next to the system's text); the dark theme keeps egui's own curve. At 200 % both
    // make little difference.
    v.text_options.subpixel_binning = false;
    if !t.dark() {
        v.text_options.color_transfer_function = egui::epaint::FontColorTransferFunction::Gamma(0.75);
    }
    v
}

/// Point egui's own style at the resolved Raff mode for this pass. The framework
/// leaves egui's style to the app (`EguiStyle::App`) and its root env rewrites the
/// style each frame, so this runs in the app's UI pass before any drawing: without
/// it egui stays on its dark default and every raw surface (the document tab's
/// cover fill, the home icon, mode pills, dialogs) stayed dark in light mode
/// (Sayed, 30 Dec 2026). Both egui theme branches get the same visuals, so a
/// window or popup drawn from either branch matches; the saved choice, not the
/// system branch, owns the palette.
pub fn sync_egui(ui: &mut egui::Ui, kind: ThemeKind) {
    let t = Tokens::for_kind(kind);
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("pdfcraft-theme"), t));
    let v = visuals_for(&t);
    if ui.visuals() != &v {
        ui.style_mut().visuals = v.clone();
    }
    // Writing a theme style asks egui to discard the pass, so the branches
    // (which popups and windows draw from) are written only when the resolved
    // mode changes, not every frame.
    let synced = egui::Id::unique("pdfcraft-theme-synced");
    if ui.ctx().data(|d| d.get_temp::<ThemeKind>(synced)) != Some(kind) {
        ui.ctx().data_mut(|d| d.insert_temp(synced, kind));
        for theme in [egui::Theme::Light, egui::Theme::Dark] {
            ui.ctx().style_mut_of(theme, |style| style.visuals = v.clone());
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn egui_visuals_follow_the_resolved_mode() {
        // The document tab stayed near-black in light mode because egui's
        // visuals were never synced (30 Dec 2026): light must be light.
        let light = visuals_for(&Tokens::for_kind(ThemeKind::Light));
        assert!(!light.dark_mode);
        assert!(light.panel_fill.r() > 0xC0 && light.widgets.inactive.bg_fill.r() > 0xC0);
        let dark = visuals_for(&Tokens::for_kind(ThemeKind::Dark));
        assert!(dark.dark_mode);
        assert!(dark.panel_fill.r() < 0x40 && dark.widgets.inactive.bg_fill.r() < 0x40);
    }
}
