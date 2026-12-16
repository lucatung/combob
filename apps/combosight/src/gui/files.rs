//! Saving and opening workflow files from the window: the New, Open, Save, and Save As actions,
//! workflow state, and the unsaved-changes guard.
//!
//! [`Files`] remembers which file the workflow came from and which document state was saved, so it
//! can tell whether closing or replacing the workflow would lose work. An action that would
//! discard the workflow asks whether to save it first.

use combosight_workflow::Workflow;

#[cfg(not(target_arch = "wasm32"))]
#[path = "files/native.rs"]
mod platform;
#[cfg(target_arch = "wasm32")]
#[path = "files/web.rs"]
mod platform;

pub(super) use platform::Files;

const DEFAULT_FILE_NAME: &str = "workflow";

/// What the workspace must do after a file action finished.
pub(super) enum Effect {
    /// Continue with this workflow in place of the current one.
    Replace(Workflow),
    /// The window may close.
    #[allow(dead_code)]
    Close,
}
