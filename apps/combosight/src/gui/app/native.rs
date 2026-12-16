//! Native winit application lifecycle: Tokio executor, hidden startup window, and `--smoke-test`.

use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

use super::{FrameOutcome, WindowState, update_wait};
use crate::gui::fonts;
use crate::gui::logo;
use crate::gui::render::Renderer;
use crate::gui::theme;
use crate::gui::workspace::Workspace;

const SMOKE_FRAMES: u32 = 120;
const SMOKE_TIMEOUT: Duration = Duration::from_secs(120);

pub(crate) enum UserEvent {
    Repaint,
    RepaintAt(Instant),
}

pub(crate) struct App {
    executor: Option<tokio::runtime::Runtime>,
    proxy: EventLoopProxy<UserEvent>,
    window: Option<WindowState>,
    workspace: Workspace,
    title: String,
    applied_theme: theme::ThemeMode,
    repaint_pending: Arc<AtomicBool>,
    next_repaint: Option<Instant>,
    smoke: bool,
    smoke_start: Option<Instant>,
    smoke_frames: u32,
    started: Instant,
    failure: Option<String>,
}

impl App {
    pub(crate) fn new(
        executor: tokio::runtime::Runtime,
        proxy: EventLoopProxy<UserEvent>,
        workspace: Workspace,
        repaint_pending: Arc<AtomicBool>,
        smoke: bool,
    ) -> Self {
        Self {
            executor: Some(executor),
            proxy,
            window: None,
            workspace,
            title: String::new(),
            applied_theme: theme::ThemeMode::current(),
            repaint_pending,
            next_repaint: None,
            smoke,
            smoke_start: None,
            smoke_frames: 0,
            started: Instant::now(),
            failure: None,
        }
    }

    pub(crate) fn into_failure(self) -> Option<String> {
        self.failure
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: impl ToString) {
        let message = error.to_string();
        eprintln!("{message}");
        self.failure = Some(message);
        event_loop.exit();
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        self.repaint_pending.store(false, Ordering::Release);
        self.next_repaint = None;
        let now = Instant::now();
        let Some(state) = self.window.as_mut() else {
            return;
        };
        let outcome = match state.draw(
            &mut self.workspace,
            &mut self.applied_theme,
            &mut self.title,
            self.smoke,
            |_| {},
        ) {
            Ok(outcome) => outcome,
            Err(error) => {
                self.fail(event_loop, error);
                return;
            }
        };
        if matches!(outcome, FrameOutcome::Close) {
            event_loop.exit();
            return;
        }
        // Count only frames that were actually presented.
        if self.smoke && matches!(outcome, FrameOutcome::Presented) {
            let start = *self.smoke_start.get_or_insert(now);
            self.smoke_frames += 1;
            if self.smoke_frames == SMOKE_FRAMES {
                let seconds = start.elapsed().as_secs_f64();
                println!(
                    "combosight smoke: frames={} elapsed_s={seconds:.3} fps={:.1} adapter={}",
                    self.smoke_frames,
                    f64::from(self.smoke_frames - 1) / seconds,
                    state.renderer.adapter_name
                );
                event_loop.exit();
            }
        }
        if self.smoke && self.started.elapsed() > SMOKE_TIMEOUT {
            self.fail(event_loop, "GPU smoke test timed out");
        }
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let current_theme = theme::ThemeMode::current();
        self.applied_theme = current_theme;
        let result = (|| -> Result<WindowState, Box<dyn Error>> {
            // Stay hidden through GPU setup and the first frame, so the user never sees the native
            // default size or an empty client area.
            let window = Arc::new(
                event_loop.create_window(
                    Window::default_attributes()
                        .with_visible(false)
                        .with_title("ComboSight")
                        .with_window_icon(logo::window_icon())
                        .with_theme(Some(current_theme.winit_theme()))
                        .with_inner_size(window_size(event_loop)),
                )?,
            );
            let renderer = self
                .executor
                .as_ref()
                .expect("tokio runtime active while window is running")
                .block_on(Renderer::new(window.clone()))?;
            println!("GPU: {}", renderer.adapter_name);
            self.workspace.attach_window(window.clone());
            let proxy = self.proxy.clone();
            Ok(WindowState::new(
                window,
                renderer,
                fonts::install,
                move |delay| {
                    if delay.is_zero() {
                        let _ = proxy.send_event(UserEvent::Repaint);
                    } else if let Some(when) = Instant::now().checked_add(delay) {
                        let _ = proxy.send_event(UserEvent::RepaintAt(when));
                    }
                },
            ))
        })();
        match result {
            Ok(state) => {
                let window = state.window.clone();
                self.window = Some(state);
                // Some backends cannot present to a hidden window; the redraw below repeats the
                // frame once it is visible.
                self.redraw(event_loop);
                if self.failure.is_none() {
                    window.set_visible(true);
                    window.request_redraw();
                }
            }
            Err(error) => self.fail(event_loop, error),
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Repaint => {
                self.next_repaint = None;
                if let Some(state) = &self.window {
                    state.window.request_redraw();
                }
            }
            UserEvent::RepaintAt(when) => {
                if when <= Instant::now() {
                    self.next_repaint = None;
                    if let Some(state) = &self.window {
                        state.window.request_redraw();
                    }
                } else {
                    self.next_repaint = Some(match self.next_repaint {
                        Some(existing) => existing.min(when),
                        None => when,
                    });
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        // Handle RedrawRequested before egui-winit, which returns `repaint: true` for it and would
        // otherwise schedule an unconditional redraw every frame.
        if matches!(event, WindowEvent::RedrawRequested) {
            self.redraw(event_loop);
            return;
        }
        let Some(state) = &mut self.window else {
            return;
        };
        if state.handle_event(&event) {
            state.window.request_redraw();
        }
        if matches!(event, WindowEvent::CloseRequested) {
            self.workspace.request_close();
            if self.workspace.close_allowed() {
                event_loop.exit();
            } else {
                state.window.request_redraw();
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        update_wait(event_loop, self.window.as_ref(), &mut self.next_repaint);
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.workspace.shutdown();
        self.workspace.chat().host.stop_turn();
        if let Some(runtime) = self.workspace.chat().host.runtime()
            && let Err(error) = runtime.shutdown()
        {
            self.failure = Some(error.to_string());
        }
        // Bound teardown so a slow or unreachable `spawn_blocking` provider probe cannot hang exit.
        if let Some(executor) = self.executor.take() {
            executor.shutdown_timeout(Duration::from_secs(2));
        }
    }
}

/// The preferred window size, shrunk to fit the primary monitor so a window opened on a small or
/// a high-DPI screen is not clipped.
fn window_size(event_loop: &ActiveEventLoop) -> winit::dpi::LogicalSize<f64> {
    const PREFERRED: winit::dpi::LogicalSize<f64> = winit::dpi::LogicalSize::new(1440.0, 900.0);
    let Some(monitor) = event_loop.primary_monitor() else {
        return PREFERRED;
    };
    let size = monitor.size();
    let scale = monitor.scale_factor();
    let width = size.width as f64 / scale;
    let height = size.height as f64 / scale;
    winit::dpi::LogicalSize::new(
        PREFERRED.width.min(width * 0.9),
        PREFERRED.height.min(height * 0.9),
    )
}
