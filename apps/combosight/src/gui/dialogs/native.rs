//! Native asynchronous file and folder picker dialogs.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use combosight_utils::i18n::LocalizedDynamicText;
use combosight_workflow::{NodeId, PathKind, Wake};
use rfd::AsyncFileDialog;
use tokio::runtime::Handle;
use winit::window::Window;

use super::{PathCompletion, PathTarget};

/// Which native picker to show.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::gui) enum PathDialog {
    OpenFile,
    OpenFolder,
    SaveFile,
}

struct Pending {
    target: PathTarget,
    reply: Receiver<Option<PathBuf>>,
}

/// Runs at most one native path dialog at a time without blocking the UI.
pub(in crate::gui) struct Dialogs {
    runtime: Handle,
    wake: Wake,
    window: Option<Arc<Window>>,
    pending: Option<Pending>,
}

impl Dialogs {
    pub(in crate::gui) fn new(runtime: Handle, wake: Wake) -> Self {
        Self {
            runtime,
            wake,
            window: None,
            pending: None,
        }
    }

    pub(in crate::gui) fn attach_window(&mut self, window: Arc<Window>) {
        self.window = Some(window);
    }

    pub(in crate::gui) fn busy(&self) -> bool {
        self.pending.is_some()
    }

    /// Opens `dialog` as `kind` for `target`, returning whether it started.
    pub(in crate::gui) fn pick(
        &mut self,
        target: PathTarget,
        kind: PathDialog,
        mut dialog: AsyncFileDialog,
    ) -> bool {
        if self.busy() {
            return false;
        }

        if let Some(window) = &self.window {
            dialog = dialog.set_parent(window.as_ref());
        }

        let (sender, receiver) = mpsc::channel();
        let wake = self.wake.clone();
        self.runtime.spawn(async move {
            let selected = match kind {
                PathDialog::OpenFile => dialog.pick_file().await,
                PathDialog::OpenFolder => dialog.pick_folder().await,
                PathDialog::SaveFile => dialog.save_file().await,
            };
            let _ = sender.send(selected.map(|path| path.path().to_owned()));
            wake();
        });
        self.pending = Some(Pending {
            target,
            reply: receiver,
        });
        true
    }

    /// Takes a completed selection. Disconnection is reported separately from cancellation.
    pub(in crate::gui) fn poll(&mut self) -> Result<Option<PathCompletion>, PathTarget> {
        let Some(pending) = self.pending.as_ref() else {
            return Ok(None);
        };
        let path = match pending.reply.try_recv() {
            Ok(reply) => reply,
            Err(TryRecvError::Empty) => return Ok(None),
            Err(TryRecvError::Disconnected) => {
                let pending = self.pending.take().expect("pending path dialog");
                return Err(pending.target);
            }
        };
        let target = self.pending.take().expect("pending path dialog").target;
        Ok(Some(PathCompletion { target, path }))
    }

    pub(in crate::gui) fn take_notice(&mut self) -> Option<String> {
        None
    }

    pub(in crate::gui) fn pick_parameter(
        &mut self,
        node: NodeId,
        parameter: &'static str,
        kind: PathKind,
        current: &str,
        label: &str,
    ) -> bool {
        let current = PathBuf::from(current.trim());
        let mut dialog = AsyncFileDialog::new().set_title(picker_title(kind, label));
        if let Some(directory) = picker_directory(&current) {
            dialog = dialog.set_directory(directory);
        }
        if kind == PathKind::SaveFile
            && let Some(name) = current.file_name()
        {
            dialog = dialog.set_file_name(name.to_string_lossy());
        }
        let dialog_kind = match kind {
            PathKind::File | PathKind::FileOrFolder => PathDialog::OpenFile,
            PathKind::Folder => PathDialog::OpenFolder,
            PathKind::SaveFile => PathDialog::SaveFile,
        };
        self.pick(
            PathTarget::Parameter { node, parameter },
            dialog_kind,
            dialog,
        )
    }
}

fn picker_title(kind: PathKind, label: &str) -> String {
    let lowered = label.to_lowercase();
    match kind {
        PathKind::SaveFile => {
            LocalizedDynamicText::new(format!("Save {lowered}"), format!("保存{lowered}"))
                .render()
                .to_owned()
        }
        _ => LocalizedDynamicText::new(format!("Choose {lowered}"), format!("选择{lowered}"))
            .render()
            .to_owned(),
    }
}

fn picker_directory(current: &Path) -> Option<&Path> {
    if current.is_dir() {
        return Some(current);
    }
    current
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
}
