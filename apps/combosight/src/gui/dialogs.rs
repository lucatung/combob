//! Shared asynchronous dialogs for workflow and node paths.

use std::path::PathBuf;

use combosight_workflow::NodeId;

#[cfg(not(target_arch = "wasm32"))]
#[path = "dialogs/native.rs"]
mod platform;
#[cfg(target_arch = "wasm32")]
#[path = "dialogs/web.rs"]
mod platform;

pub(super) use platform::Dialogs;
#[cfg(not(target_arch = "wasm32"))]
pub(super) use platform::PathDialog;

/// Who owns a path picker result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PathTarget {
    Workflow,
    #[allow(dead_code)]
    Parameter {
        node: NodeId,
        parameter: &'static str,
    },
}

/// A completed native path selection. `None` means the user cancelled.
pub(super) struct PathCompletion {
    pub(super) target: PathTarget,
    pub(super) path: Option<PathBuf>,
}
