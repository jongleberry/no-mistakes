use super::{AnalysisDataset, Arc, Path};
use crate::codebase::analysis_session::AnalysisSession;
use crate::config::v2::schema::FilesystemConfig;

impl AnalysisSession {
    #[doc(hidden)]
    pub fn prepared_snapshot(
        &self,
        root: &Path,
    ) -> Arc<crate::codebase::ts_source::VisiblePathSnapshot> {
        self.dataset(root).visible_paths_arc()
    }

    #[doc(hidden)]
    pub fn source_settings(&self, root: &Path, config: Option<&Path>) -> FilesystemConfig {
        self.dataset(root)
            .source_config(config)
            .map(|config| config.filesystem.clone())
            .unwrap_or_default()
    }

    /// Reuse one discovery, config cache and backing store for reports with
    /// different read policies. Derived facts belong to their policy.
    #[doc(hidden)]
    pub fn project_sources(&self, root: &Path) -> anyhow::Result<Arc<Self>> {
        let dataset = self.dataset(root);
        dataset.root_sources.configure_reads(
            root,
            &FilesystemConfig {
                max_file_size: Some(0),
                ..Default::default()
            },
        )?;
        let snapshot = Arc::new(dataset.visible_paths.policy_projection());
        let mut view =
            AnalysisDataset::from_snapshot_observed(root, snapshot, self.observer().cloned());
        view.config_path = dataset.config_path.clone();
        view.config = dataset.config.clone();
        let session = Self::new(self.observer().cloned());
        session.dataset_with(root, |_| view);
        Ok(session)
    }
}
