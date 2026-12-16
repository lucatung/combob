//! WebAssembly path dialog coordinator: browsers cannot expose local OS paths to node parameters.

use combosight_utils::i18n::localized;
use combosight_workflow::{NodeId, PathKind};

use super::{PathCompletion, PathTarget};

pub(in crate::gui) struct Dialogs {
    notice: Option<String>,
}

impl Dialogs {
    pub(in crate::gui) fn new() -> Self {
        Self { notice: None }
    }

    pub(in crate::gui) fn busy(&self) -> bool {
        false
    }

    pub(in crate::gui) fn poll(&mut self) -> Result<Option<PathCompletion>, PathTarget> {
        Ok(None)
    }

    pub(in crate::gui) fn take_notice(&mut self) -> Option<String> {
        self.notice.take()
    }

    pub(in crate::gui) fn pick_parameter(
        &mut self,
        _node: NodeId,
        _parameter: &'static str,
        _kind: PathKind,
        _current: &str,
        _label: &str,
    ) -> bool {
        self.notice = Some(
            localized!(
                "Local filesystem paths are not available in WebAssembly.",
                "WebAssembly 版本不支持本地文件路径。"
            )
            .to_owned(),
        );
        false
    }
}
