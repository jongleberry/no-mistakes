use super::{BaselineCoverage, BaselineRun};
use anyhow::Result;
use std::{collections::BTreeSet, path::PathBuf};

impl BaselineRun {
    #[doc(hidden)]
    pub fn coverage(
        &self,
        config: &crate::config::v2::NoMistakesConfig,
        plan: &crate::codebase::check_facts::CheckFactPlan,
        files: &[PathBuf],
        session: &crate::codebase::analysis_session::AnalysisSession,
        directives: &crate::codebase::rules::disable_directive_audit::PreparedDisableDirectives,
    ) -> Result<BaselineCoverage> {
        let candidates: BTreeSet<_> = self
            .baseline
            .iter()
            .flat_map(|doc| &doc.entries)
            .filter(|entry| {
                matches!(
                    entry.kind.as_str(),
                    "advisory:queues-check"
                        | "advisory:invalid-disable-directive"
                        | "advisory:unused-disable-directive"
                )
            })
            .map(|entry| self.root.join(&entry.file))
            .collect();
        let mut deleted = crate::codebase::ts_source::discover_files_from_visible(
            &self.root,
            &config.filesystem.skip_directories,
            &candidates.into_iter().collect::<Vec<_>>(),
        );
        deleted.retain(|path| {
            std::fs::symlink_metadata(path)
                .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
        });
        Ok(BaselineCoverage::planned(&self.root, config, plan)?
            .with_observed_advisories(config, files, &deleted, session, directives)?
            .with_legacy_ownerless_recovery(config, plan, self.baseline.as_ref(), session))
    }
}
