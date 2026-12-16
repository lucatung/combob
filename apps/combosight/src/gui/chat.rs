//! The Agent panel, implemented on native targets and stubbed out on WebAssembly.

#[cfg(not(target_arch = "wasm32"))]
#[path = "chat/native.rs"]
mod platform;
#[cfg(target_arch = "wasm32")]
#[path = "chat/web.rs"]
mod platform;

pub use platform::Chat;
