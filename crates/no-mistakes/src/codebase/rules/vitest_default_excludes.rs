use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::check_outcome::CheckInputFailure;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::reread_source;
pub use no_mistakes_testing_engine::vitest_default_excludes::RULE_ID;
pub(crate) use no_mistakes_testing_engine::vitest_default_excludes::{
    collect_prepared, finding_for, has_candidate_exports, only_var_unknown, CheckMode,
};
use rayon::prelude::*;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
};

mod options;
mod prerequisites;
#[doc(hidden)]
pub use prerequisites::fallback_files;
mod standalone;
pub(super) use options::collect_application_errors;
use options::{applications, Application};
pub use standalone::check_with_files;

#[doc(hidden)]
pub fn required_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Arc<BTreeSet<PathBuf>>> {
    Ok(Arc::new(
        applications(root, config, files)?
            .into_iter()
            .map(|app| app.path)
            .collect(),
    ))
}

pub(crate) fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    let normalized_root = normalize_path(root);
    let apps = applications(&normalized_root, config, files)?;
    let lint = prerequisites::prepare(&normalized_root, config, &apps, facts, sources)?;
    let batches: Result<Vec<_>> = apps
        .into_par_iter()
        .map(|app| {
            let coverage = lint.contains(&app.path);
            let result = check_application(&normalized_root, app, facts, sources, coverage);
            match session {
                Some(session) => session.capture_check_result(RULE_ID, result),
                None => result.map(Some),
            }
        })
        .collect();
    let mut findings: Vec<_> = batches?.into_iter().flatten().flatten().collect();
    super::sort_findings(&mut findings);
    Ok(findings)
}

fn check_application(
    root: &Path,
    app: Application<'_>,
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    lint_covers_var: bool,
) -> Result<Vec<RuleFinding>> {
    let file = relative_slash_path(root, &app.path);
    let Some(file_facts) = facts.and_then(|facts| facts.ts.get(&app.path)) else {
        anyhow::bail!("{RULE_ID}: missing prepared facts for {file}");
    };
    if let Some(message) = &file_facts.parse_error {
        if reread_source(sources, &app.path).is_some_and(|source| {
            crate::codebase::ts_source::has_disable_file_comment(&source, RULE_ID)
        }) {
            return Ok(Vec::new());
        }
        return Err(CheckInputFailure {
            file: Some(PathBuf::from(file)),
            property: Some("test.exclude".into()),
            message: format!(
                "{message}. Repair the Vitest config so {RULE_ID} can verify test.exclude."
            ),
        }
        .into());
    }
    let imports = facts.and_then(|facts| facts.vitest_exclude_imports.get(&app.path));
    let arrays = match app.mode {
        CheckMode::DefaultExport => &file_facts.vitest_default_excludes.default_export,
        CheckMode::TestLiterals => &file_facts.vitest_default_excludes.test_literals,
    };
    Ok(arrays
        .iter()
        .flat_map(|candidate| candidate.resolve(imports))
        .filter(|array| !(lint_covers_var && only_var_unknown(array, imports)))
        .filter_map(|array| finding_for(&array, &app.required_globs, app.message, &file, imports))
        .collect())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
