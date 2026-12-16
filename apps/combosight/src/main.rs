//! The `combosight` binary: the ComboSight desktop and WebAssembly application.
//!
//! On native targets, `main` parses options, creates the event loop, the Tokio runtime, and the
//! agent host, and hands them to the winit [`App`]. On `wasm32`, `main` loads browser preferences
//! and spawns the winit event loop against the page canvas without the agent or communication
//! crates. Everything that must reach the UI thread from elsewhere goes through the event-loop
//! proxy as a [`UserEvent`].
//!
//! ```text
//! cargo run -p combosight
//! ```

// Release builds hide the console window; debug builds keep it so `--smoke-test` stdout and
// `eprintln!` diagnostics are visible.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod gui;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use combosight_workflow::Wake;
use winit::event_loop::{ControlFlow, EventLoop};

use gui::{App, UserEvent, Workspace};

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use combosight::agent::host::{AgentHost, Options};
    use combosight::config::AppConfig;
    use combosight_utils::i18n::Language;
    use gui::ThemeMode;
    use gui::chat::Chat;

    let options = Options::parse(std::env::args().skip(1)).unwrap_or_else(|error| error.exit());
    let (config, settings_path) =
        AppConfig::load_with_path(options.config.as_deref(), !options.smoke)?;
    if let Some(language) = config.app.language.as_deref() {
        match language.trim().to_ascii_lowercase().as_str() {
            "zh" | "zh-cn" | "chinese" => Language::Chinese.set(),
            "en" | "english" => Language::English.set(),
            _ => {}
        }
    }
    ThemeMode::from_config(config.app.theme.as_deref()).set();
    let event_loop = EventLoop::<UserEvent>::with_user_event().build()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();
    let executor = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("combosight-async")
        .enable_all()
        .build()?;
    // Coalesce wakes so fast live runs do not flood the UI event queue.
    let wake_proxy = proxy.clone();
    let repaint_pending = Arc::new(AtomicBool::new(false));
    let pending = repaint_pending.clone();
    let wake: Wake = Arc::new(move || {
        if !pending.swap(true, Ordering::Release) {
            let _ = wake_proxy.send_event(UserEvent::Repaint);
        }
    });
    let host = AgentHost::with_config(executor.handle().clone(), wake.clone(), config)?;
    let chat = Chat::new(host);
    let workspace = Workspace::new(chat, wake, executor.handle().clone(), settings_path);
    let mut app = App::new(executor, proxy, workspace, repaint_pending, options.smoke);
    event_loop.run_app(&mut app)?;
    if let Some(error) = app.into_failure() {
        return Err(error.into());
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use gui::WebSettings;
    use winit::platform::web::EventLoopExtWebSys;

    std::panic::set_hook(Box::new(|info| {
        gui::show_web_error(&info.to_string());
    }));
    let settings = WebSettings::load();
    settings.theme.set();
    let event_loop = match EventLoop::<UserEvent>::with_user_event().build() {
        Ok(event_loop) => event_loop,
        Err(error) => {
            gui::show_web_error(&error.to_string());
            return;
        }
    };
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();
    let wake_proxy = proxy.clone();
    let repaint_pending = Arc::new(AtomicBool::new(false));
    let pending = repaint_pending.clone();
    let wake: Wake = Arc::new(move || {
        if !pending.swap(true, Ordering::Release) {
            let _ = wake_proxy.send_event(UserEvent::Repaint);
        }
    });
    let workspace = Workspace::new(wake, settings);
    let app = App::new(proxy, workspace, repaint_pending);
    event_loop.spawn_app(app);
}
