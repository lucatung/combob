//! Browser-backed workflow open/save state and modals for WebAssembly.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use combosight_utils::i18n::{LocalizedDynamicText, localized};
use combosight_workflow::document::{self, EXTENSION};
use combosight_workflow::{Wake, Workflow};
use egui::{Context, Frame, Id, Layout, RichText};
use rfd::AsyncFileDialog;
use wasm_bindgen::JsCast;

use super::{DEFAULT_FILE_NAME, Effect};
use crate::gui::dialogs::Dialogs;
use crate::gui::theme;

#[derive(Clone, Copy)]
enum Intent {
    New,
    Open,
}

struct OpenedFile {
    name: String,
    bytes: Vec<u8>,
}

struct SaveAsPrompt {
    file_name: String,
    then: Option<Intent>,
}

/// Browser-backed workflow open/save state for WebAssembly.
pub(in crate::gui) struct Files {
    wake: Wake,
    name: Option<String>,
    saved_document_id: u64,
    pending_open: Option<Receiver<Option<OpenedFile>>>,
    confirm: Option<Intent>,
    save_as: Option<SaveAsPrompt>,
    notice: Option<String>,
}

impl Files {
    pub(in crate::gui) fn new(wake: Wake) -> Self {
        Self {
            wake,
            name: None,
            saved_document_id: Workflow::new().document_id(),
            pending_open: None,
            confirm: None,
            save_as: None,
            notice: None,
        }
    }

    pub(in crate::gui) fn busy(&self) -> bool {
        self.pending_open.is_some() || self.confirm.is_some() || self.save_as.is_some()
    }

    pub(in crate::gui) fn title(&self, workflow: &Workflow) -> String {
        let name = self
            .name
            .as_deref()
            .unwrap_or_else(|| localized!("Untitled", "未命名"));
        let star = if self.is_dirty(workflow) { "*" } else { "" };
        format!("{name}{star} - ComboSight")
    }

    pub(in crate::gui) fn new_workflow(
        &mut self,
        workflow: &Workflow,
        _dialogs: &mut Dialogs,
    ) -> Option<Effect> {
        self.start(Intent::New, workflow)
    }

    pub(in crate::gui) fn open(
        &mut self,
        workflow: &Workflow,
        _dialogs: &mut Dialogs,
    ) -> Option<Effect> {
        self.start(Intent::Open, workflow)
    }

    pub(in crate::gui) fn save(&mut self, workflow: &Workflow, _dialogs: &mut Dialogs) {
        if !self.busy() {
            let file_name = self.default_file_name();
            self.download(&file_name, workflow);
        }
    }

    pub(in crate::gui) fn save_as(&mut self, _dialogs: &mut Dialogs) {
        if !self.busy() {
            self.save_as = Some(SaveAsPrompt {
                file_name: self.default_file_name(),
                then: None,
            });
        }
    }

    pub(in crate::gui) fn poll(
        &mut self,
        _workflow: &Workflow,
        _dialogs: &mut Dialogs,
    ) -> Option<Effect> {
        let receiver = self.pending_open.as_ref()?;
        let reply = match receiver.try_recv() {
            Ok(reply) => reply,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                self.pending_open = None;
                return None;
            }
        };
        self.pending_open = None;
        let OpenedFile {
            name: file_name,
            bytes,
        } = reply?;
        let text = match String::from_utf8(bytes) {
            Ok(text) => text,
            Err(error) => {
                self.notice = Some(format!("Could not open {file_name}: {error}"));
                return None;
            }
        };
        match document::from_json(&text) {
            Ok(workflow) => {
                self.saved_document_id = workflow.document_id();
                self.name = Some(file_name);
                Some(Effect::Replace(workflow))
            }
            Err(error) => {
                self.notice = Some(format!("Could not open {file_name}: {error}"));
                None
            }
        }
    }

    pub(in crate::gui) fn finish_path(
        &mut self,
        _path: Option<PathBuf>,
        _workflow: &Workflow,
        _dialogs: &mut Dialogs,
    ) -> Option<Effect> {
        None
    }

    pub(in crate::gui) fn cancel_path(&mut self) {}

    pub(in crate::gui) fn show_modals(
        &mut self,
        ctx: &Context,
        workflow: &Workflow,
    ) -> Option<Effect> {
        if let Some(effect) = self.show_confirm_modal(ctx, workflow) {
            return Some(effect);
        }
        self.show_save_as_modal(ctx, workflow)
    }

    pub(in crate::gui) fn take_notice(&mut self) -> Option<String> {
        self.notice.take()
    }

    fn is_dirty(&self, workflow: &Workflow) -> bool {
        workflow.document_id() != self.saved_document_id
    }

    fn default_file_name(&self) -> String {
        self.name
            .clone()
            .unwrap_or_else(|| format!("{DEFAULT_FILE_NAME}.{EXTENSION}"))
    }

    fn start(&mut self, intent: Intent, workflow: &Workflow) -> Option<Effect> {
        if self.busy() {
            return None;
        }
        if !self.is_dirty(workflow) {
            return self.perform(intent);
        }
        self.confirm = Some(intent);
        None
    }

    fn perform(&mut self, intent: Intent) -> Option<Effect> {
        match intent {
            Intent::New => {
                let workflow = Workflow::new();
                self.name = None;
                self.saved_document_id = workflow.document_id();
                Some(Effect::Replace(workflow))
            }
            Intent::Open => {
                self.pick_open_file();
                None
            }
        }
    }

    fn pick_open_file(&mut self) {
        let dialog = AsyncFileDialog::new()
            .set_title(localized!("Open workflow", "打开工作流"))
            .add_filter(
                localized!("ComboSight workflow", "ComboSight 工作流"),
                &[EXTENSION],
            );
        let (sender, receiver) = mpsc::channel();
        let wake = self.wake.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let result = match dialog.pick_file().await {
                Some(handle) => Some(OpenedFile {
                    name: handle.file_name(),
                    bytes: handle.read().await,
                }),
                None => None,
            };
            let _ = sender.send(result);
            wake();
        });
        self.pending_open = Some(receiver);
    }

    fn download(&mut self, file_name: &str, workflow: &Workflow) -> bool {
        let file_name = normalize_file_name(file_name);
        let json = document::to_json(workflow);
        match trigger_browser_download(&file_name, &json) {
            Ok(()) => {
                self.name = Some(file_name);
                self.saved_document_id = workflow.document_id();
                true
            }
            Err(error) => {
                self.notice = Some(format!("Could not save workflow: {error}"));
                false
            }
        }
    }

    fn show_confirm_modal(&mut self, ctx: &Context, workflow: &Workflow) -> Option<Effect> {
        let intent = self.confirm?;
        let palette = theme::palette();
        let modal_id = Id::unique("unsaved-changes-modal");
        let name = self.name.as_deref().map_or_else(
            || localized!("the untitled workflow", "未命名的工作流").to_owned(),
            |name| format!("\"{name}\""),
        );
        enum Choice {
            None,
            Save,
            Discard,
            Cancel,
        }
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
                ui.heading(localized!("Unsaved changes", "未保存的更改"));
                ui.add_space(6.0);
                ui.label(
                    LocalizedDynamicText::new(
                        format!("Do you want to save the changes to {name}?"),
                        format!("是否保存对 {name} 的更改？"),
                    )
                    .render()
                    .to_owned(),
                );
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    let save = ui.add(
                        egui::Button::new(
                            RichText::new(localized!("Save", "保存")).color(palette.on_accent),
                        )
                        .fill(palette.accent)
                        .stroke(egui::Stroke::NONE),
                    );
                    let discard = ui.button(localized!("Don't Save", "不保存"));
                    let cancel = ui.button(localized!("Cancel", "取消"));
                    if save.clicked() {
                        Choice::Save
                    } else if discard.clicked() {
                        Choice::Discard
                    } else if cancel.clicked() {
                        Choice::Cancel
                    } else {
                        Choice::None
                    }
                })
                .inner
            });
        if response.should_close() || matches!(response.inner, Choice::Cancel) {
            self.confirm = None;
            return None;
        }
        match response.inner {
            Choice::Save => {
                self.confirm = None;
                let file_name = self.default_file_name();
                if self.download(&file_name, workflow) {
                    self.perform(intent)
                } else {
                    None
                }
            }
            Choice::Discard => {
                self.confirm = None;
                self.perform(intent)
            }
            Choice::Cancel | Choice::None => None,
        }
    }

    fn show_save_as_modal(&mut self, ctx: &Context, workflow: &Workflow) -> Option<Effect> {
        let prompt = self.save_as.as_mut()?;
        let palette = theme::palette();
        let modal_id = Id::unique("save-as-modal");
        enum Choice {
            None,
            Save,
            Cancel,
        }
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
                ui.heading(localized!("Save workflow", "保存工作流"));
                ui.add_space(8.0);
                let input = ui.add(
                    egui::TextEdit::singleline(&mut prompt.file_name).desired_width(f32::INFINITY),
                );
                let submitted =
                    input.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                ui.add_space(12.0);
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    let save = ui.add(
                        egui::Button::new(
                            RichText::new(localized!("Save", "保存")).color(palette.on_accent),
                        )
                        .fill(palette.accent)
                        .stroke(egui::Stroke::NONE),
                    );
                    let cancel = ui.button(localized!("Cancel", "取消"));
                    if save.clicked() || submitted {
                        Choice::Save
                    } else if cancel.clicked() {
                        Choice::Cancel
                    } else {
                        Choice::None
                    }
                })
                .inner
            });
        if response.should_close() || matches!(response.inner, Choice::Cancel) {
            self.save_as = None;
            return None;
        }
        if matches!(response.inner, Choice::Save) {
            let prompt = self.save_as.take()?;
            if self.download(&prompt.file_name, workflow) {
                return prompt.then.and_then(|intent| self.perform(intent));
            }
        }
        None
    }
}

fn normalize_file_name(name: &str) -> String {
    let trimmed = name.trim();
    let base = if trimmed.is_empty() {
        DEFAULT_FILE_NAME
    } else {
        trimmed
    };
    let suffix = format!(".{EXTENSION}");
    if base.ends_with(&suffix) {
        base.to_owned()
    } else {
        format!("{base}{suffix}")
    }
}

fn trigger_browser_download(file_name: &str, text: &str) -> Result<(), String> {
    let window = web_sys::window().ok_or("browser window unavailable")?;
    let document = window.document().ok_or("browser document unavailable")?;
    let parts = js_sys::Array::new();
    parts.push(&wasm_bindgen::JsValue::from_str(text));
    let options = web_sys::BlobPropertyBag::new();
    options.set_type("application/json;charset=utf-8");
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &options)
        .map_err(|_| "failed to construct workflow blob")?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)
        .map_err(|_| "failed to create download URL")?;
    let element = document
        .create_element("a")
        .map_err(|_| "failed to create download link")?;
    let anchor: web_sys::HtmlAnchorElement = element
        .dyn_into()
        .map_err(|_| "failed to cast download link")?;
    anchor.set_href(&url);
    anchor.set_download(file_name);
    anchor.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}
