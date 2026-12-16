//! No-op agent panel stub for WebAssembly, where `combosight-agent` is excluded.

use combosight_utils::i18n::LocalizedDynamicText;
use combosight_workflow::Workbench;
use egui::Ui;

use crate::gui::settings::WebSettings;

pub struct Chat {
    settings: WebSettings,
}

impl Chat {
    pub const AVAILABLE: bool = false;

    pub fn new(settings: WebSettings) -> Self {
        Self { settings }
    }

    pub fn settings(&self) -> WebSettings {
        self.settings
    }

    pub fn set_settings(&mut self, settings: WebSettings) {
        self.settings = settings;
    }

    pub fn show_fps(&self) -> bool {
        self.settings.show_fps
    }

    pub fn busy(&self) -> bool {
        false
    }

    pub fn status(&self) -> Option<&LocalizedDynamicText> {
        None
    }

    pub fn ensure_models_loaded(&mut self) {}

    pub fn poll(&mut self, _bench: &mut Workbench) {}

    pub fn take_layout_changed(&mut self) -> bool {
        false
    }

    pub fn workbench_replaced(&mut self) {}

    pub fn show(&mut self, _ui: &mut Ui) {}
}
