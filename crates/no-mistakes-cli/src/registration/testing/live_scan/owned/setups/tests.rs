use super::ConfiguredSetups;
use std::path::Path;

impl ConfiguredSetups {
    pub(in crate::registration::testing::live_scan) fn unknown_without_gap(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            projects: Vec::new(),
            runtime: None,
            known: false,
            configs_known: false,
            gap: None,
        }
    }
}
