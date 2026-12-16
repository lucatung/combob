//! The workspace: the toolbar, operator palette, canvas, inspector, agent panel, and status bar
//! that make up the main window, and the one [`Workbench`] they all edit.
//!
//! [`Workspace::update`] runs once per frame on the UI thread. It measures the frame rate for the
//! status bar, collects the engine's newest report and the agent's pending requests first, so every
//! panel draws the same state, and then lays the panels out around the canvas.

#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;
use std::time::Duration;

use combosight_utils::i18n::localized;
use combosight_workflow::{EngineState, ParamValue, Wake, Workbench, Workflow};
use egui::{
    Align, CentralPanel, Frame, Key, KeyboardShortcut, Layout, Margin, Modifiers, Panel, Rect,
    RichText, Sense, Ui, Vec2, vec2,
};
use web_time::Instant;
#[cfg(not(target_arch = "wasm32"))]
use winit::window::Window;

use super::canvas::Canvas;
use super::chat::Chat;
use super::dialogs::{Dialogs, PathTarget};
use super::files::{Effect, Files};
use super::inspector::Inspector;
use super::palette::Palette;
use super::settings::Settings;
#[cfg(target_arch = "wasm32")]
use super::settings::WebSettings;
use super::theme;
use super::widgets::{self, ButtonKind, Icon, ToolButton};

const NOTICE_LIFETIME: Duration = Duration::from_secs(6);
const TOOLBAR_GROUP_GAP: f32 = 16.0;

const NEW_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
const OPEN_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const SAVE_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
const SAVE_AS_SHORTCUT: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::S);
const UNDO_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
const REDO_SHORTCUT: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z);
const REDO_Y_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Y);
const TOGGLE_LEFT_PANEL_SHORTCUT: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND, Key::B);
const TOGGLE_RIGHT_PANEL_SHORTCUT: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::B);
const TOGGLE_BOTTOM_PANEL_SHORTCUT: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND, Key::J);

/// The main window's content and state.
pub struct Workspace {
    bench: Workbench,
    /// Handed to every workbench, so a workbench made for a new or opened workflow wakes the
    /// window like the first one.
    wake: Wake,
    files: Files,
    dialogs: Dialogs,
    /// Set when the window may close: it was clean, or the user dealt with the unsaved changes.
    close_allowed: bool,
    chat: Chat,
    canvas: Canvas,
    palette: Palette,
    inspector: Inspector,
    settings: Settings,
    left_panel_open: bool,
    right_panel_open: bool,
    bottom_panel_open: bool,
    /// A message from a refused action, shown in the status bar for a few seconds.
    notice: Option<(String, Instant)>,
    /// Frames per second of the frame being drawn, smoothed across recent frames.
    fps: u32,
    /// Frame interval smoothed across recent frames; `fps` is its reciprocal.
    frame_time: Option<Duration>,
    /// End of the previous frame, used to measure the frame interval.
    last_frame: Option<Instant>,
}

impl Workspace {
    /// Creates the workspace around a new, empty workflow. File dialogs run on `runtime`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(
        chat: Chat,
        wake: Wake,
        runtime: tokio::runtime::Handle,
        settings_path: Option<PathBuf>,
    ) -> Self {
        Self::with_parts(
            chat,
            wake.clone(),
            Files::new(runtime.clone(), wake.clone()),
            Dialogs::new(runtime, wake),
            Settings::new(settings_path),
        )
    }

    /// Creates the workspace around a new, empty workflow for WebAssembly.
    #[cfg(target_arch = "wasm32")]
    pub fn new(wake: Wake, web_settings: WebSettings) -> Self {
        Self::with_parts(
            Chat::new(web_settings),
            wake.clone(),
            Files::new(wake),
            Dialogs::new(),
            Settings::new(),
        )
    }

    fn with_parts(
        chat: Chat,
        wake: Wake,
        files: Files,
        dialogs: Dialogs,
        settings: Settings,
    ) -> Self {
        let bench = Workbench::new(Workflow::new(), wake.clone());
        Self {
            bench,
            files,
            dialogs,
            wake,
            close_allowed: false,
            chat,
            canvas: Canvas::new(),
            palette: Palette::new(),
            inspector: Inspector::new(),
            settings,
            left_panel_open: true,
            right_panel_open: true,
            bottom_panel_open: false,
            notice: None,
            fps: 0,
            frame_time: None,
            last_frame: None,
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn chat(&self) -> &Chat {
        &self.chat
    }

    /// Makes `window` the owner of the file dialogs.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn attach_window(&mut self, window: Arc<Window>) {
        self.files.attach_window(window.clone());
        self.dialogs.attach_window(window);
    }

    /// The window title: the file name, a star for unsaved changes, and the app name.
    pub fn title(&self) -> String {
        self.files.title(self.bench.workflow())
    }

    /// Asks to close the window. Unsaved changes are asked about first, so the window stays open
    /// until [`close_allowed`](Self::close_allowed) turns true.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn request_close(&mut self) {
        let effect = self.files.close(self.bench.workflow(), &mut self.dialogs);
        self.apply(effect);
    }

    /// Whether the window may close now.
    pub fn close_allowed(&self) -> bool {
        self.close_allowed
    }

    /// Whether anything is still changing without user input, so the window must keep drawing.
    pub fn animating(&self) -> bool {
        self.chat.busy() || self.bench.state() != EngineState::Idle
    }

    /// Stops background work before the window closes.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn shutdown(&mut self) {
        self.bench.stop_live();
    }

    /// Measures the interval since the previous frame and updates the smoothed frame rate.
    fn measure_fps(&mut self) {
        const IDLE_GAP: Duration = Duration::from_millis(500);
        let now = Instant::now();
        if let Some(previous) = self.last_frame.replace(now) {
            let interval = now.duration_since(previous);
            if interval > Duration::ZERO && interval < IDLE_GAP {
                self.frame_time = Some(match self.frame_time {
                    None => interval,
                    Some(smoothed) => smoothed * 9 / 10 + interval / 10,
                });
            }
        }
        self.fps = self.frame_time.map_or(0, |frame_time| {
            let micros = frame_time.as_micros().max(1);
            ((1_000_000 + micros / 2) / micros) as u32
        });
    }

    /// Runs one frame into the root `ui`: applies pending work, then draws every panel.
    pub fn update(&mut self, ui: &mut Ui, adapter: &str) {
        self.measure_fps();
        let ctx = ui.ctx().clone();
        self.bench.poll();
        self.chat.poll(&mut self.bench);
        if self.chat.take_layout_changed() {
            self.canvas.request_fit();
        }
        let effect = self.files.poll(self.bench.workflow(), &mut self.dialogs);
        self.apply(effect);
        let notice = self.files.take_notice();
        self.set_notice(notice);
        self.poll_path_dialog();
        self.file_shortcuts(&ctx);
        self.panel_shortcuts(&ctx);
        self.history_shortcuts(&ctx);
        if ctx.input(|input| {
            input.key_pressed(Key::F5) || (input.modifiers.command && input.key_pressed(Key::Enter))
        }) && self.bench.state() == EngineState::Idle
        {
            if self.bench.workflow().is_empty() {
                self.set_notice(Some(
                    localized!(
                        "The workflow has no nodes to run; add some first.",
                        "工作流中没有可运行的节点，请先添加节点。"
                    )
                    .into(),
                ));
            } else {
                self.bench.run_once();
            }
        }
        if let Some((_, since)) = &self.notice {
            if since.elapsed() > NOTICE_LIFETIME {
                self.notice = None;
            } else {
                ctx.request_repaint_after(NOTICE_LIFETIME.saturating_sub(since.elapsed()));
            }
        }

        Panel::top("toolbar")
            .frame(panel_frame(Margin::symmetric(12, 6)))
            .show_separator_line(true)
            .show(ui, |ui| self.toolbar(ui));
        Panel::bottom("status")
            .frame(panel_frame(Margin::symmetric(12, 4)))
            .show_separator_line(true)
            .show(ui, |ui| self.status_bar(ui, adapter));
        if self.left_panel_open {
            Panel::left("palette")
                .frame(panel_frame(Margin::symmetric(10, 8)))
                .show_separator_line(true)
                .exact_size(240.0)
                .resizable(false)
                .show(ui, |ui| {
                    if let Some(operator) = self.palette.show(ui) {
                        let notice = self.canvas.add_at_center(&mut self.bench, operator);
                        self.set_notice(notice);
                    }
                });
        }
        if self.right_panel_open {
            // At max width, the inspector is twice as wide as the remaining center canvas.
            let max_width = (ui.available_width() * (2.0 / 3.0)).max(300.0);
            Panel::right("inspector")
                .frame(panel_frame(Margin::symmetric(12, 8)))
                .show_separator_line(true)
                .default_size(360.0)
                .size_range(300.0..=max_width)
                .resizable(true)
                .show(ui, |ui| self.inspector_panel(ui));
        }
        if Chat::AVAILABLE && self.bottom_panel_open {
            let max_height = (ui.available_height() * 0.7).max(200.0);
            Panel::bottom("agent")
                .frame(panel_frame(Margin::symmetric(12, 8)))
                .show_separator_line(true)
                .default_size(260.0)
                .size_range(160.0..=max_height)
                .resizable(true)
                .show(ui, |ui| self.chat.show(ui));
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(theme::palette().canvas))
            .show(ui, |ui| {
                let notice = self.canvas.show(ui, &mut self.bench, &mut self.dialogs);
                self.set_notice(notice);
            });
        let notice = self.dialogs.take_notice();
        self.set_notice(notice);
        let effect = self.files.show_modals(&ctx, self.bench.workflow());
        self.apply(effect);
        let notice = self.files.take_notice();
        self.set_notice(notice);
        if self.settings.show(&ctx, &mut self.chat) {
            self.set_notice(Some(localized!("Settings saved.", "设置已保存。").into()));
        }
    }

    fn set_notice(&mut self, notice: Option<String>) {
        if let Some(message) = notice {
            self.notice = Some((message, Instant::now()));
        }
    }

    fn poll_path_dialog(&mut self) {
        match self.dialogs.poll() {
            Ok(Some(completion)) => match completion.target {
                PathTarget::Workflow => {
                    let effect = self.files.finish_path(
                        completion.path,
                        self.bench.workflow(),
                        &mut self.dialogs,
                    );
                    self.apply(effect);
                }
                PathTarget::Parameter { node, parameter } => {
                    if let Some(path) = completion.path {
                        let result = self.bench.workflow_mut().set_param(
                            node,
                            parameter,
                            ParamValue::Text(path.display().to_string()),
                        );
                        self.set_notice(result.err().map(|error| error.to_string()));
                    }
                }
            },
            Ok(None) => {}
            Err(target) => {
                if target == PathTarget::Workflow {
                    self.files.cancel_path();
                }
                self.set_notice(Some(
                    localized!(
                        "The path chooser closed unexpectedly.",
                        "路径选择器意外关闭。"
                    )
                    .into(),
                ));
            }
        }
    }

    fn file_shortcuts(&mut self, ctx: &egui::Context) {
        let (new, open, save_as, save) = ctx.input_mut(|input| {
            (
                input.consume_shortcut(&NEW_SHORTCUT),
                input.consume_shortcut(&OPEN_SHORTCUT),
                input.consume_shortcut(&SAVE_AS_SHORTCUT),
                input.consume_shortcut(&SAVE_SHORTCUT),
            )
        });
        let effect = if new {
            self.files
                .new_workflow(self.bench.workflow(), &mut self.dialogs)
        } else if open {
            self.files.open(self.bench.workflow(), &mut self.dialogs)
        } else {
            if save_as {
                self.files.save_as(&mut self.dialogs);
            } else if save {
                self.files.save(self.bench.workflow(), &mut self.dialogs);
            }
            None
        };
        self.apply(effect);
    }

    fn panel_shortcuts(&mut self, ctx: &egui::Context) {
        let (toggle_right, toggle_left, toggle_bottom) = ctx.input_mut(|input| {
            (
                input.consume_shortcut(&TOGGLE_RIGHT_PANEL_SHORTCUT),
                input.consume_shortcut(&TOGGLE_LEFT_PANEL_SHORTCUT),
                input.consume_shortcut(&TOGGLE_BOTTOM_PANEL_SHORTCUT),
            )
        });
        if toggle_left {
            self.left_panel_open = !self.left_panel_open;
        }
        if toggle_right {
            self.right_panel_open = !self.right_panel_open;
        }
        if Chat::AVAILABLE && toggle_bottom {
            self.toggle_bottom_panel();
        }
    }

    fn toggle_bottom_panel(&mut self) {
        self.bottom_panel_open = !self.bottom_panel_open;
        if self.bottom_panel_open {
            self.chat.ensure_models_loaded();
        }
    }

    fn history_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let (redo, undo) = ctx.input_mut(|input| {
            (
                input.consume_shortcut(&REDO_SHORTCUT) || input.consume_shortcut(&REDO_Y_SHORTCUT),
                input.consume_shortcut(&UNDO_SHORTCUT),
            )
        });
        if redo && self.bench.redo() || undo && self.bench.undo() {
            self.canvas.request_fit();
        }
    }

    /// Carries out what a file action decided.
    fn apply(&mut self, effect: Option<Effect>) {
        match effect {
            Some(Effect::Replace(workflow)) => {
                self.bench.stop_live();
                self.bench = Workbench::new(workflow, self.wake.clone());
                self.canvas = Canvas::new();
                self.inspector = Inspector::new();
                self.chat.workbench_replaced();
            }
            Some(Effect::Close) => self.close_allowed = true,
            None => {}
        }
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        let state = self.bench.state();
        row(ui, 30.0, |ui| {
            let idle = !self.files.busy() && !self.dialogs.busy();
            let mut effect = None;
            if ToolButton::new(Icon::New, localized!("New", "新建"))
                .enabled(idle)
                .show(ui)
                .on_hover_text(localized!(
                    "Start a new workflow (Ctrl+N)",
                    "新建工作流 (Ctrl+N)"
                ))
                .clicked()
            {
                effect = self
                    .files
                    .new_workflow(self.bench.workflow(), &mut self.dialogs);
            }
            if ToolButton::new(Icon::Open, localized!("Open", "打开"))
                .enabled(idle)
                .show(ui)
                .on_hover_text(localized!(
                    "Open a saved workflow (Ctrl+O)",
                    "打开已保存的工作流 (Ctrl+O)"
                ))
                .clicked()
            {
                effect = self.files.open(self.bench.workflow(), &mut self.dialogs);
            }
            if ToolButton::new(Icon::Save, localized!("Save", "保存"))
                .enabled(idle)
                .show(ui)
                .on_hover_text(localized!(
                    "Save the workflow (Ctrl+S)",
                    "保存工作流 (Ctrl+S)"
                ))
                .clicked()
            {
                self.files.save(self.bench.workflow(), &mut self.dialogs);
            }
            if ToolButton::new(Icon::SaveAs, localized!("Save As", "另存为"))
                .enabled(idle)
                .show(ui)
                .on_hover_text(localized!(
                    "Save the workflow under another name (Ctrl+Shift+S)",
                    "将工作流另存为新名称 (Ctrl+Shift+S)"
                ))
                .clicked()
            {
                self.files.save_as(&mut self.dialogs);
            }
            self.apply(effect);
            ui.add_space(TOOLBAR_GROUP_GAP);
            if ToolButton::new(Icon::Undo, localized!("Undo", "撤销"))
                .enabled(self.bench.workflow().can_undo())
                .show(ui)
                .on_hover_text(localized!(
                    "Undo the last workflow edit (Ctrl/Cmd+Z)",
                    "撤销上一次工作流编辑 (Ctrl/Cmd+Z)"
                ))
                .clicked()
                && self.bench.undo()
            {
                self.canvas.request_fit();
            }
            if ToolButton::new(Icon::Redo, localized!("Redo", "重做"))
                .enabled(self.bench.workflow().can_redo())
                .show(ui)
                .on_hover_text(localized!(
                    "Redo the last undone edit (Ctrl/Cmd+Shift+Z or Ctrl/Cmd+Y)",
                    "重做上一次被撤销的编辑 (Ctrl/Cmd+Shift+Z 或 Ctrl/Cmd+Y)"
                ))
                .clicked()
                && self.bench.redo()
            {
                self.canvas.request_fit();
            }
            ui.add_space(TOOLBAR_GROUP_GAP);
            let live = state == EngineState::Live;
            // An empty workflow has nothing to run, and running it live would spin the worker
            // evaluating nothing. Live stays clickable as Stop while it runs, even when the
            // canvas empties during the run.
            let empty = self.bench.workflow().is_empty();
            let running = state == EngineState::Running;
            if ToolButton::new(Icon::Play, localized!("Run", "运行"))
                .kind(ButtonKind::Primary)
                .enabled(state == EngineState::Idle && !empty)
                .busy(running)
                .show(ui)
                .on_hover_text(if running {
                    localized!("The workflow is running", "工作流正在运行")
                } else {
                    localized!("Run the workflow once (F5)", "运行一次工作流 (F5)")
                })
                .clicked()
            {
                self.bench.run_once();
            }
            let live_button = ToolButton::new(
                if live { Icon::Stop } else { Icon::Live },
                if live {
                    localized!("Stop", "停止")
                } else {
                    localized!("Live", "连续运行")
                },
            )
            .kind(if live {
                ButtonKind::Live
            } else {
                ButtonKind::Secondary
            })
            .enabled(state != EngineState::Running && (!empty || live))
            .show(ui)
            .on_hover_text(localized!(
                "Run the workflow continuously",
                "连续运行工作流"
            ));
            if live_button.clicked() {
                if live {
                    self.bench.stop_live();
                } else {
                    self.bench.start_live();
                }
            }
            ui.add_space(TOOLBAR_GROUP_GAP);
            if ToolButton::new(Icon::Fit, localized!("Fit", "适应视图"))
                .show(ui)
                .on_hover_text(localized!(
                    "Fit the graph into the view (F)",
                    "将图适配到视图 (F)"
                ))
                .clicked()
            {
                self.canvas.request_fit();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ToolButton::new(Icon::Settings, localized!("Settings", "设置"))
                    .show(ui)
                    .on_hover_text(localized!("Configure application settings", "配置应用设置"))
                    .clicked()
                {
                    self.settings.open(&self.chat);
                }
                ui.add_space(TOOLBAR_GROUP_GAP);
                if panel_toggle_button(
                    ui,
                    self.right_panel_open,
                    Icon::PanelRight,
                    Icon::PanelRightOff,
                    localized!(
                        "Toggle right panel (Ctrl+Shift+B)",
                        "切换右侧面板 (Ctrl+Shift+B)"
                    ),
                ) {
                    self.right_panel_open = !self.right_panel_open;
                }
                if Chat::AVAILABLE
                    && panel_toggle_button(
                        ui,
                        self.bottom_panel_open,
                        Icon::PanelBottom,
                        Icon::PanelBottomOff,
                        localized!("Toggle bottom panel (Ctrl+J)", "切换底部面板 (Ctrl+J)"),
                    )
                {
                    self.toggle_bottom_panel();
                }
                if panel_toggle_button(
                    ui,
                    self.left_panel_open,
                    Icon::PanelLeft,
                    Icon::PanelLeftOff,
                    localized!("Toggle left panel (Ctrl+B)", "切换左侧面板 (Ctrl+B)"),
                ) {
                    self.left_panel_open = !self.left_panel_open;
                }
            });
        });
    }

    fn inspector_panel(&mut self, ui: &mut Ui) {
        ui.add_space(2.0);
        ui.label(RichText::new(localized!("Inspector", "检查器")).heading());
        ui.add_space(6.0);
        let selected = self.canvas.primary();
        let notice = self.inspector.show(ui, &mut self.bench, selected);
        self.set_notice(notice);
    }

    fn status_bar(&mut self, ui: &mut Ui, adapter: &str) {
        let palette = theme::palette();
        let show_fps = self.settings.show_fps(self.chat.show_fps());
        row(ui, 22.0, |ui| {
            let small = |text: String| RichText::new(text).small().color(palette.text_dim);
            ui.label(small(adapter.to_owned()));
            if show_fps {
                ui.label(small("·".into()));
                ui.label(small(format!("{} fps", self.fps)));
            }
            if let Some((message, _)) = &self.notice {
                ui.label(small("·".into()));
                ui.add(
                    egui::Label::new(RichText::new(message).small().color(palette.warning))
                        .truncate(),
                );
            }
            if let Some(status) = self.chat.status() {
                ui.label(small("·".into()));
                ui.add(
                    egui::Label::new(
                        RichText::new(status.render())
                            .small()
                            .color(palette.text_dim),
                    )
                    .truncate(),
                );
            }
        });
    }
}

/// An icon-only toggle button in the toolbar for panel visibility controls.
fn panel_toggle_button(
    ui: &mut Ui,
    open: bool,
    open_icon: Icon,
    closed_icon: Icon,
    tooltip: &str,
) -> bool {
    let palette = theme::palette();
    let (rect, response) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let pressed = response.is_pointer_button_down_on();
        let fill = if pressed || hovered {
            palette.surface_hover
        } else {
            palette.surface
        };
        let border_color = if response.has_focus() {
            palette.ring
        } else if hovered {
            palette.control_border_hover
        } else {
            palette.control_border
        };
        let painter = ui.painter();
        painter.rect_filled(rect, theme::RADIUS_MD, fill);
        painter.rect_stroke(
            rect,
            theme::RADIUS_MD,
            theme::stroke(1.0, border_color),
            egui::StrokeKind::Inside,
        );
        let icon = if open { open_icon } else { closed_icon };
        let tint = if open || hovered {
            palette.text
        } else {
            palette.text_dim
        };
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(15.0));
        widgets::paint_icon(ui, icon_rect, icon, tint);
    }
    response.on_hover_text(tooltip).clicked()
}

/// Lays out `add_contents` left to right in a row `height` points tall, with every item centered
/// vertically. Unlike `horizontal_centered`, it does not claim the rest of the panel's height.
fn row(ui: &mut Ui, height: f32, add_contents: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), height),
        Layout::left_to_right(Align::Center),
        add_contents,
    );
}

fn panel_frame(margin: Margin) -> Frame {
    Frame::NONE
        .fill(theme::palette().panel)
        .inner_margin(margin)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use combosight::agent::host::AgentHost;

    use super::*;

    fn workspace_fixture() -> (Workspace, tokio::runtime::Runtime) {
        let executor = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        let wake: Wake = Arc::new(|| {});
        let host = AgentHost::with_model_loader(
            executor.handle().clone(),
            wake.clone(),
            Arc::new(|_| Err("offline".into())),
        )
        .unwrap();
        let workspace = Workspace::new(Chat::new(host), wake, executor.handle().clone(), None);
        (workspace, executor)
    }

    fn key_event(key: Key, modifiers: Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn run_frame_with_key(workspace: &mut Workspace, ctx: &egui::Context, event: egui::Event) {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 800.0))),
                events: vec![event],
                ..Default::default()
            },
            |ui| workspace.update(ui, "Test GPU"),
        );
        output.textures_delta.clear();
    }

    #[test]
    fn panel_shortcuts_toggle_left_right_and_bottom_panels() {
        let (mut workspace, _executor) = workspace_fixture();
        let ctx = egui::Context::default();
        theme::apply(&ctx);

        assert!(workspace.left_panel_open);
        assert!(workspace.right_panel_open);
        assert!(!workspace.bottom_panel_open);

        // Ctrl+B toggles the left panel only.
        run_frame_with_key(&mut workspace, &ctx, key_event(Key::B, Modifiers::COMMAND));
        assert!(!workspace.left_panel_open);
        assert!(workspace.right_panel_open);
        assert!(!workspace.bottom_panel_open);

        // Ctrl+Shift+B toggles the right panel without affecting the left panel.
        run_frame_with_key(
            &mut workspace,
            &ctx,
            key_event(Key::B, Modifiers::COMMAND.plus(Modifiers::SHIFT)),
        );
        assert!(!workspace.left_panel_open);
        assert!(!workspace.right_panel_open);
        assert!(!workspace.bottom_panel_open);

        // Ctrl+J expands the bottom panel and kicks off the initial model refresh.
        run_frame_with_key(&mut workspace, &ctx, key_event(Key::J, Modifiers::COMMAND));
        assert!(workspace.bottom_panel_open);
        assert!(workspace.chat.host.loading_models || workspace.chat.host.models_status.is_some());

        // Ctrl+J again collapses the bottom panel.
        run_frame_with_key(&mut workspace, &ctx, key_event(Key::J, Modifiers::COMMAND));
        assert!(!workspace.bottom_panel_open);
    }
}
