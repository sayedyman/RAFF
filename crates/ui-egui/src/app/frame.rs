use super::PdfCraftApp;

use craft::ui::runtime::commands::{FireSource, Fired};
use craft::ui::runtime::frame::FrameInput;
use craft::ui::shell::embed;

impl PdfCraftApp {
    /// The app's part of [`eframe::App::raw_input_hook`], before egui reads the frame's input:
    /// the runtime hands over what it gathered since the last frame (the commands fired) and takes this frame's root values,
    /// command states and host. eframe calls the hook once per frame, before the first pass, so
    /// a second pass of the same frame runs on what this call set and fires nothing twice.
    pub(super) fn prepare_raw_input(&mut self, ctx: &egui::Context, _raw: &mut egui::RawInput) {
        // The toolkit gives the undecorated window its caption back whenever it changes the window's flags (maximize,
        // restore, ...): take it off again before the frame is laid out.
        #[cfg(target_os = "windows")]
        if let Some(window_frame) = self.window_frame.as_mut() {
            window_frame();
        }
        // Preferences and the control channel only change `title_bar_choice`; the window follows on the
        // next frame. Asking the policy again when nothing changed would re-read the platform each frame.
        if self.applied_title_bar != Some(self.title_bar_choice) {
            self.applied_title_bar = Some(self.title_bar_choice);
            self.set_title_bar_choice(ctx, self.title_bar_choice);
        }
        self.control_before_input(ctx);
        let typing_refused = std::mem::take(&mut self.typing_refused);
        // Typing is not a shortcut (Sayed, 29 Dec 2026): a plain or Shift key pressed
        // while a text field has the keyboard is the field's typing, so the command
        // bound to it (V, H and the other single-letter tools) does not run. The
        // framework's routing already holds typing for its own text fields; Raff's
        // raw egui fields (the settings rows, the zoom field) are not framework
        // text stops, so their presses reach the keymap as shortcuts and are
        // dropped here, where the fired commands are handed over. Removing the key
        // event from the raw input does not work: the runtime reads a lone
        // one-character text event back as that key's press. The shell's F screen
        // mode is refused the same way in `chrome::shell`, which is where the mode
        // the shell ends the pass with is applied. Ctrl/Cmd/Alt chords still run.
        let typing = self.text_input_active;
        embed::before_input(ctx, |output| {
            for fired in &output.fired {
                // A key pressed with typing the field refused (⌘S right after Enter) goes with the refusal.
                if typing_refused && fired.source == FireSource::Key {
                    continue;
                }
                if typing && typing_swallows(fired) {
                    continue;
                }
                self.run_fired(ctx, fired);
            }
            for declined in &output.declined {
                if typing && typing_swallows(declined) {
                    continue;
                }
                self.run_declined(declined);
            }
            self.sync_host_locale();
            let commands = crate::commands::catalog::command_input(self, ctx);
            FrameInput::new(self.root_env(ctx)).commands(commands).host(self.host.clone())
        });
        self.last_frame_active = self.active_ids().map(|(_, id)| id);
        self.stats_tick();
    }

    fn sync_host_locale(&mut self) {
        let Some(catalogs) = self.host.i18n() else { return };
        let language = crate::i18n::Lang::from_pref(&self.language);
        let date_language = self.session.date_language().unwrap_or(language.code());
        if self.host_date_language.as_deref() != Some(date_language) {
            catalogs.set_dates(craft_i18n::DateFormat::new(&craft_i18n::Region::from_tag(date_language)));
            self.host_date_language = Some(date_language.to_string());
        }
        let lang = catalogs.from_code(language.code()).unwrap_or(craft_i18n::Lang::EN);
        if self.host.lang() != lang {
            self.host = std::sync::Arc::new(self.host.with_lang(lang));
        }
    }
}

/// Whether `fired` is a plain or Shift key press that typing in a text field
/// swallows: the single-letter tool keys, the arrows and their kin. The function
/// keys that work while typing keep working (F8 shows the interface, F3 steps the
/// find), as the keymap's typing rule allows them.
fn typing_swallows(fired: &Fired) -> bool {
    fired.source == FireSource::Key
        && !fired.mods.cmd
        && !fired.mods.ctrl
        && !fired.mods.alt
        && !matches!(fired.command.id.as_str(), crate::viewer_prefs::TOGGLE | "find.next" | "find.previous")
}

#[cfg(test)]
mod tests {
    use super::typing_swallows;
    use craft::keymap::{CommandRef, Mods};
    use craft::ui::runtime::commands::{FirePhase, FireSource, Fired};

    fn fired(id: &str, mods: Mods) -> Fired {
        Fired::new(CommandRef::new(id), FireSource::Key, FirePhase::Press, 0.0).mods(mods)
    }

    #[test]
    fn plain_typing_keys_are_swallowed_and_chords_are_not() {
        // The library-search bug: F, V and H typed into a focused field are typing,
        // never the screen-mode or tool shortcuts bound to them.
        assert!(typing_swallows(&fired("view.select_tool", Mods::NONE)));
        assert!(typing_swallows(&fired("view.hand_tool", Mods::NONE)));
        assert!(typing_swallows(&fired("view.select_tool", Mods { shift: true, ..Mods::NONE })));
        assert!(!typing_swallows(&fired("file.save", Mods { cmd: true, ..Mods::NONE })));
        assert!(!typing_swallows(&fired("file.save", Mods { ctrl: true, ..Mods::NONE })));
        assert!(!typing_swallows(&fired("view.select_tool", Mods { alt: true, ..Mods::NONE })));
        // The function keys that work while typing keep working.
        assert!(!typing_swallows(&fired(crate::viewer_prefs::TOGGLE, Mods::NONE)));
        assert!(!typing_swallows(&fired("find.next", Mods::NONE)));
    }
}
