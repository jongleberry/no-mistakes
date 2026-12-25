use super::outcomes::register_demand;
use super::{Path, PathBuf, PreparedFilesystemRuleInputs, Result};
use crate::codebase::rules::filesystem_dispatch::preserved;
use crate::codebase::rules::{file_allowed_by_roots_and_skip, skip_dir_set};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

impl PreparedFilesystemRuleInputs<'_> {
    /// Runs a rule with advisories, which the dispatcher cannot return, and
    /// does for it what the dispatcher does for the others: it narrows the
    /// files, trusts the ones outside the root, registers the sources, and
    /// keeps a failure with its rule.
    #[doc(hidden)]
    pub fn run_with_advisories(
        &self,
        root: &Path,
        config: &crate::config::v2::NoMistakesConfig,
        rule_id: &str,
        files: &[PathBuf],
        facts: Option<&crate::codebase::check_facts::CheckFactMap>,
        run: impl FnOnce(&[PathBuf]) -> Result<AnalysisDiagnostics>,
    ) -> Result<AnalysisDiagnostics> {
        let roots = preserved::filesystem_rule_preserved_roots(root, config, rule_id)?;
        let skip = skip_dir_set(config);
        let candidates: Vec<_> = files
            .iter()
            .filter(|path| file_allowed_by_roots_and_skip(root, &skip, path, &roots))
            .cloned()
            .collect();
        let external: Vec<_> = candidates
            .iter()
            .filter(|path| !path.starts_with(root))
            .cloned()
            .collect();
        self.sources.register_trusted_regular_paths(&external, &[]);
        let Some(session) = self.session else {
            return run(&candidates);
        };
        let demand = register_demand(
            root,
            config,
            rule_id,
            &candidates,
            facts,
            &self.sources,
            session,
        );
        session.capture_check_result(rule_id, demand)?;
        let result = session.capture_check_result(rule_id, run(&candidates))?;
        super::outcomes::report_unresolved_vitest(config, rule_id, self.vitest_catalog, session);
        Ok(result.unwrap_or_default())
    }
}
