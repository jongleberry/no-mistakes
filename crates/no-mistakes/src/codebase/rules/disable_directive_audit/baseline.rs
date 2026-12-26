use super::{
    scopes, selector_exclusions, BTreeSet, DisableDirectivePolicy, NoMistakesConfig, PathBuf,
    PreparedDisableDirectives, Result,
};

impl PreparedDisableDirectives {
    pub(crate) fn baseline_paths_with_deleted(
        &self,
        config: &NoMistakesConfig,
        deleted: &[PathBuf],
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> Result<BTreeSet<PathBuf>> {
        let mut paths = self.baseline_paths.clone();
        if !deleted.is_empty()
            && config.report_unused_disable_directives != DisableDirectivePolicy::Report
        {
            let exclusions = selector_exclusions::SelectorExclusions::from_config(config);
            paths.extend(
                scopes::comment_scopes(
                    &self.root,
                    config,
                    deleted,
                    &[],
                    super::super::selected_rule_files,
                    Some(session),
                    &exclusions,
                )?
                .into_keys(),
            );
        }
        Ok(paths)
    }
}
