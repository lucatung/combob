//! The desktop application: window loop, GPU renderer, and egui panels.
//!
//! `app` owns the window and runs each frame, `render` draws the egui output with wgpu, and
//! `workspace` lays out the panels around the node `canvas`. Only the binary uses this module.

mod app;
mod canvas;
pub(crate) mod chat;
mod cloud_view;
mod dialogs;
mod files;
#[cfg(not(target_arch = "wasm32"))]
mod fonts;
mod inspector;
#[cfg(not(target_arch = "wasm32"))]
mod logo;
mod palette;
pub(crate) mod render;
mod settings;
mod theme;
mod widgets;
mod workspace;

#[cfg(target_arch = "wasm32")]
pub(crate) use app::show_web_error;
pub(crate) use app::{App, UserEvent};
#[cfg(target_arch = "wasm32")]
pub(crate) use settings::WebSettings;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use theme::ThemeMode;
pub(crate) use workspace::Workspace;
