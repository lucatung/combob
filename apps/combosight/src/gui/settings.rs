//! The settings modal and its persisted representation.

#[cfg(not(target_arch = "wasm32"))]
#[path = "settings/native.rs"]
mod platform;
#[cfg(target_arch = "wasm32")]
#[path = "settings/web.rs"]
mod platform;

pub(super) use platform::Settings;
#[cfg(target_arch = "wasm32")]
pub(crate) use platform::WebSettings;
