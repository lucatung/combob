//! WebAssembly winit application lifecycle: canvas attachment and async WebGPU/WebGL2 setup.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use wasm_bindgen::JsCast;
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::platform::web::WindowAttributesExtWebSys;
use winit::window::{Window, WindowId};

use super::{WindowState, update_wait};
use crate::gui::render::Renderer;
use crate::gui::theme;
use crate::gui::workspace::Workspace;

pub(crate) enum UserEvent {
    Repaint,
    RepaintAt(Instant),
    RendererReady(Result<Box<(Arc<Window>, Renderer)>, String>),
}

pub(crate) struct App {
    proxy: EventLoopProxy<UserEvent>,
    window: Option<WindowState>,
    initializing: bool,
    workspace: Workspace,
    title: String,
    applied_theme: theme::ThemeMode,
    repaint_pending: Arc<AtomicBool>,
    next_repaint: Option<Instant>,
}

impl App {
    pub(crate) fn new(
        proxy: EventLoopProxy<UserEvent>,
        workspace: Workspace,
        repaint_pending: Arc<AtomicBool>,
    ) -> Self {
        Self {
            proxy,
            window: None,
            initializing: false,
            workspace,
            title: String::new(),
            applied_theme: theme::ThemeMode::current(),
            repaint_pending,
            next_repaint: None,
        }
    }

    fn redraw(&mut self) {
        self.repaint_pending.store(false, Ordering::Release);
        self.next_repaint = None;
        let Some(state) = self.window.as_mut() else {
            return;
        };
        if let Err(error) = state.draw(
            &mut self.workspace,
            &mut self.applied_theme,
            &mut self.title,
            false,
            set_web_title,
        ) {
            show_web_error(&error.to_string());
        }
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() || self.initializing {
            return;
        }
        self.applied_theme = theme::ThemeMode::current();
        let canvas = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.get_element_by_id("combosight-canvas"))
            .and_then(|element| element.dyn_into::<web_sys::HtmlCanvasElement>().ok());
        let mut attrs = Window::default_attributes().with_title("ComboSight");
        attrs = if let Some(canvas) = canvas {
            attrs.with_canvas(Some(canvas))
        } else {
            attrs.with_append(true)
        };
        let window = match event_loop.create_window(attrs) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                show_web_error(&error.to_string());
                return;
            }
        };
        self.initializing = true;
        let proxy = self.proxy.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let result = Renderer::new(window.clone())
                .await
                .map(|renderer| Box::new((window, renderer)))
                .map_err(|error| error.to_string());
            let _ = proxy.send_event(UserEvent::RendererReady(result));
        });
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
            UserEvent::RendererReady(result) => {
                self.initializing = false;
                match result {
                    Ok(ready) => {
                        let (window, mut renderer) = *ready;
                        web_sys::console::log_1(&format!("GPU: {}", renderer.adapter_name).into());
                        let size = window.inner_size();
                        renderer.resize(size.width, size.height);
                        hide_web_loading();
                        let proxy = self.proxy.clone();
                        let state = WindowState::new(
                            window.clone(),
                            renderer,
                            |_| {},
                            move |delay| {
                                if delay.is_zero() {
                                    let _ = proxy.send_event(UserEvent::Repaint);
                                } else if let Some(when) = Instant::now().checked_add(delay) {
                                    let _ = proxy.send_event(UserEvent::RepaintAt(when));
                                }
                            },
                        );
                        self.window = Some(state);
                        window.request_redraw();
                    }
                    Err(error) => show_web_error(&error),
                }
            }
        }
    }

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if matches!(event, WindowEvent::RedrawRequested) {
            self.redraw();
            return;
        }
        let Some(state) = &mut self.window else {
            return;
        };
        if state.handle_event(&event) {
            state.window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        update_wait(event_loop, self.window.as_ref(), &mut self.next_repaint);
    }
}

pub(crate) fn show_web_error(message: &str) {
    web_sys::console::error_1(&format!("ComboSight error: {message}").into());
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    if let Some(element) = document.get_element_by_id("loading") {
        element.set_class_name("error");
        element.set_text_content(Some(&format!("Failed to initialize ComboSight: {message}")));
    }
}

fn set_web_title(title: &str) {
    if let Some(document) = web_sys::window().and_then(|window| window.document()) {
        document.set_title(title);
    }
}

fn hide_web_loading() {
    if let Some(element) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("loading"))
    {
        element.remove();
    }
}
