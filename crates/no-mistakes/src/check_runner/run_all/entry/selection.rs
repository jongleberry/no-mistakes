use super::{AnalysisOptions, Path, Result, RuleSelection};

impl AnalysisOptions {
    pub(crate) fn selection(
        &self,
        root: &Path,
        config: Option<&Path>,
        tsconfig: Option<&Path>,
    ) -> Result<RuleSelection> {
        anyhow::ensure!(
            self.files.is_none() || self.connection_env.is_none(),
            "a live catalog requires a full check"
        );
        RuleSelection::parse(&self.only, &self.skip)?.with_files(
            root,
            self.files.as_deref(),
            config,
            tsconfig,
        )
    }
}
