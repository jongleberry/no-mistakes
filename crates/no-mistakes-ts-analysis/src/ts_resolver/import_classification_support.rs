use super::{ImportClassification, PathBuf};

impl ImportClassification {
    #[doc(hidden)]
    pub fn from_parts(
        resolver_target: Option<PathBuf>,
        workspace_target: Option<PathBuf>,
        workspace_recognized: bool,
    ) -> Self {
        Self {
            possible_targets: Vec::new(),
            resolver_target,
            workspace_target,
            workspace_recognized,
            typescript_workspace_checked: false,
        }
    }
}
