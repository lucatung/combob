//! The winit application: owns the window and the per-frame flow that ties together the egui
//! panels and the renderer.
//!
//! Shared per-frame drawing and window event translation live here; platform lifecycle differences
//! live in `app/native.rs` and `app/web.rs`.

use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

use web_time::Instant;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::Window;

use super::render::Renderer;
use super::theme;
use super::workspace::Workspace;

#[cfg(not(target_arch = "wasm32"))]
#[path = "app/native.rs"]
mod platform;
#[cfg(target_arch = "wasm32")]
#[path = "app/web.rs"]
mod platform;

#[cfg(target_arch = "wasm32")]
pub(crate) use platform::show_web_error;
pub(crate) use platform::{App, UserEvent};

enum FrameOutcome {
    Presented,
    Skipped,
    Close,
}

struct WindowState {
    window: Arc<Window>,
    renderer: Renderer,
    input: egui_winit::State,
    context: egui::Context,
}

impl WindowState {
    fn new(
        window: Arc<Window>,
        renderer: Renderer,
        install_fonts: impl FnOnce(&egui::Context),
        request_repaint: impl Fn(Duration) + Send + Sync + 'static,
    ) -> Self {
        let context = egui::Context::default();
        theme::apply(&context);
        install_fonts(&context);
        egui_extras::install_image_loaders(&context);
        context.set_request_repaint_callback(move |info| request_repaint(info.delay));
        let input = egui_winit::State::new(
            context.clone(),
            egui::ViewportId::ROOT,
            window.as_ref(),
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        Self {
            window,
            renderer,
            input,
            context,
        }
    }

    fn handle_event(&mut self, event: &WindowEvent) -> bool {
        let response = self.input.on_window_event(&self.window, event);
        if let WindowEvent::Resized(size) = event {
            self.renderer.resize(size.width, size.height);
            return true;
        }
        response.repaint
    }

    fn draw(
        &mut self,
        workspace: &mut Workspace,
        applied_theme: &mut theme::ThemeMode,
        title: &mut String,
        force_repaint: bool,
        on_title: impl FnOnce(&str),
    ) -> Result<FrameOutcome, Box<dyn Error>> {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(FrameOutcome::Skipped);
        }
        let raw = self.input.take_egui_input(&self.window);
        let output = self.context.run_ui(raw, |ui| {
            workspace.update(ui, &self.renderer.adapter_name);
        });
        if workspace.close_allowed() {
            return Ok(FrameOutcome::Close);
        }
        let new_title = workspace.title();
        if new_title != *title {
            self.window.set_title(&new_title);
            on_title(&new_title);
            *title = new_title;
        }
        let current_theme = theme::ThemeMode::current();
        if current_theme != *applied_theme {
            self.window.set_theme(Some(current_theme.winit_theme()));
            *applied_theme = current_theme;
            self.context.request_repaint();
        }
        if workspace.animating() || force_repaint {
            self.context.request_repaint();
        }
        self.input
            .handle_platform_output(&self.window, output.platform_output.clone());
        let background = self.context.global_style().visuals.panel_fill;
        let presented = self.renderer.render(&self.context, output, background)?;
        Ok(if presented {
            FrameOutcome::Presented
        } else {
            FrameOutcome::Skipped
        })
    }
}

fn update_wait(
    event_loop: &ActiveEventLoop,
    window: Option<&WindowState>,
    next_repaint: &mut Option<Instant>,
) {
    let Some(when) = *next_repaint else {
        event_loop.set_control_flow(ControlFlow::Wait);
        return;
    };
    if Instant::now() >= when {
        *next_repaint = None;
        if let Some(state) = window {
            state.window.request_redraw();
        }
        event_loop.set_control_flow(ControlFlow::Wait);
    } else {
        event_loop.set_control_flow(ControlFlow::WaitUntil(when));
    }
}
