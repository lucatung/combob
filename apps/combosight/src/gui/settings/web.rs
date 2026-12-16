//! WebAssembly settings modal persisted in browser `localStorage`.

use combosight_utils::i18n::localized;
use egui::{Context, Frame, Id, Layout, RichText};
use serde::{Deserialize, Serialize};

use crate::gui::chat::Chat;
use crate::gui::theme::{self, ThemeMode};
use crate::gui::widgets::{self, Icon, ToolButton};

const STORAGE_KEY: &str = "combosight.settings";

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
struct StoredWebSettings {
    theme: Option<String>,
    show_fps: Option<bool>,
}

/// Application preferences persisted in `localStorage` for the WebAssembly build.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct WebSettings {
    pub(crate) theme: ThemeMode,
    pub(crate) show_fps: bool,
}

impl WebSettings {
    pub(crate) fn load() -> Self {
        let Some(text) = local_storage()
            .and_then(|storage| storage.get_item(STORAGE_KEY).ok())
            .flatten()
        else {
            return Self::default();
        };
        let Ok(stored) = serde_json::from_str::<StoredWebSettings>(&text) else {
            return Self::default();
        };
        Self {
            theme: ThemeMode::from_config(stored.theme.as_deref()),
            show_fps: stored.show_fps.unwrap_or(false),
        }
    }

    pub(crate) fn save(self) {
        let Some(storage) = local_storage() else {
            return;
        };
        let stored = StoredWebSettings {
            theme: Some(self.theme.config_name().to_owned()),
            show_fps: Some(self.show_fps),
        };
        if let Ok(text) = serde_json::to_string(&stored) {
            let _ = storage.set_item(STORAGE_KEY, &text);
        }
    }
}

enum Action {
    None,
    Cancel,
    Save,
}

pub(in crate::gui) struct Settings {
    open: bool,
    draft: WebSettings,
    initial_theme: ThemeMode,
}

impl Settings {
    pub(in crate::gui) fn new() -> Self {
        Self {
            open: false,
            draft: WebSettings::default(),
            initial_theme: ThemeMode::current(),
        }
    }

    pub(in crate::gui) fn open(&mut self, chat: &Chat) {
        self.draft = chat.settings();
        self.initial_theme = ThemeMode::current();
        self.open = true;
    }

    pub(in crate::gui) fn show_fps(&self, saved: bool) -> bool {
        if self.open {
            self.draft.show_fps
        } else {
            saved
        }
    }

    pub(in crate::gui) fn show(&mut self, ctx: &Context, chat: &mut Chat) -> bool {
        if !self.open {
            return false;
        }
        let palette = theme::palette();
        let modal_id = Id::unique("settings-modal");
        let response = egui::Modal::new(modal_id)
            .area(egui::Modal::default_area(modal_id).fade_in(false))
            .backdrop_color(palette.modal_backdrop)
            .frame(
                Frame::NONE
                    .fill(palette.popover)
                    .corner_radius(theme::RADIUS_XL)
                    .inner_margin(16.0)
                    .stroke(theme::stroke(1.0, palette.border))
                    .shadow(palette.window_shadow),
            )
            .show(ctx, |ui| {
                ui.set_min_width(360.0);
                ui.heading(localized!("Settings", "设置"));
                ui.add_space(10.0);
                egui::Grid::new("application-settings")
                    .num_columns(2)
                    .spacing([16.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(localized!("Theme", "主题"));
                        let (icon, label, hint) = match self.draft.theme {
                            ThemeMode::Dark => (
                                Icon::Moon,
                                localized!("Dark", "深色"),
                                localized!("Switch to light theme", "切换到浅色主题"),
                            ),
                            ThemeMode::Light => (
                                Icon::Sun,
                                localized!("Light", "浅色"),
                                localized!("Switch to dark theme", "切换到深色主题"),
                            ),
                        };
                        if ToolButton::new(icon, label)
                            .show(ui)
                            .on_hover_text(hint)
                            .clicked()
                        {
                            self.draft.theme = self.draft.theme.toggled();
                            theme::set_mode(ui.ctx(), self.draft.theme);
                        }
                        ui.end_row();

                        ui.label(localized!("Show FPS", "显示帧率"));
                        widgets::toggle(ui, &mut self.draft.show_fps).on_hover_text(localized!(
                            "Show the frame rate in the status bar",
                            "在状态栏中显示帧率"
                        ));
                        ui.end_row();
                    });
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    let palette = theme::palette();
                    let save = ui.add(
                        egui::Button::new(
                            RichText::new(localized!("Save", "保存")).color(palette.on_accent),
                        )
                        .fill(palette.accent)
                        .stroke(egui::Stroke::NONE),
                    );
                    let cancel = ui.button(localized!("Cancel", "取消"));
                    if save.clicked() {
                        Action::Save
                    } else if cancel.clicked() {
                        Action::Cancel
                    } else {
                        Action::None
                    }
                })
                .inner
            });

        if response.should_close() || matches!(response.inner, Action::Cancel) {
            theme::set_mode(ctx, self.initial_theme);
            self.open = false;
            return false;
        }
        if !matches!(response.inner, Action::Save) {
            return false;
        }
        self.draft.save();
        theme::set_mode(ctx, self.draft.theme);
        chat.set_settings(self.draft);
        self.open = false;
        true
    }
}

fn local_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}
