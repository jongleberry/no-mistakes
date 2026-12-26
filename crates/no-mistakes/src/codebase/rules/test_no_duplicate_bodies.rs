use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan, PathMembership};
use crate::codebase::rules::analysis_policy::unanalyzable_or_advise;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::{sorted, AnalysisDiagnostics};
use no_mistakes_rule_kernel::finding::RuleFinding;
pub(crate) use no_mistakes_rules_testing::test_no_duplicate_bodies::{
    baseline, collect, groups, TestBody,
};
pub use no_mistakes_rules_testing::test_no_duplicate_bodies::RULE_ID;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

mod native;
pub(crate) mod project_paths;
pub(super) mod selection;
mod swift;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
#[doc(hidden)]
pub use project_paths::is_external_project_key;
#[doc(hidden)]
pub use selection::TestBodySelection;

pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(files);
    let selection = TestBodySelection::prepare(root, config, files, &sources)?;
    let mut plan = CheckFactPlan::default();
    selection.configure_plan(&mut plan);
    let selected_paths = selection.paths.iter().cloned().collect::<Vec<_>>();
    crate::ast::with_request_parse_cache(|| {
        crate::ast::with_token_paths(Arc::clone(&selection.paths), || {
            let facts = crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
                root,
                selected_paths.clone(),
                Vec::new(),
                plan,
                None,
                Arc::clone(&sources),
            );
            check_prepared(
                root,
                config,
                &selected_paths,
                Some(&facts),
                &sources,
                None,
                false,
            )
        })
    })
}

pub(super) fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    diagnostics_prepared(
        root,
        config,
        files,
        facts,
        sources,
        session,
        defer_suppression,
    )
    .map(|diagnostics| diagnostics.findings)
}

#[doc(hidden)]
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    let identities = facts
        .filter(|_| defer_suppression && config.rule_is_advisory(RULE_ID))
        .and_then(|facts| facts.duplicate_body_identities.as_deref());
    let selection = facts.and_then(|facts| facts.test_body_selection.as_deref());
    // Dispatch candidates and the source inventory can use different path orders.
    let candidate_paths = PathMembership::new(files);
    let applications = config.rule_applications(RULE_ID);
    let mut native_by_rule: Vec<(Vec<native::NativeEntry>, Vec<PathBuf>, bool)> = Vec::new();
    for &rule in &applications {
        let fallback;
        let selected = if let Some(selected) = selection.and_then(|s| s.paths_for(rule)) {
            selected
        } else {
            fallback = selection::selected(root, config, rule, files, sources, None)?;
            &fallback
        };
        let files_vec: Vec<_> = selected
            .iter()
            .filter(|path| {
                candidate_paths.contains(path)
                    || selection.is_some_and(|s| s.nested.contains(*path))
            })
            .cloned()
            .collect();
        let project_paths = project_paths::ProjectPaths::for_applications(root, config, [rule]);
        let policy = unanalyzable_or_advise(config, rule)?;
        let native = native::collect_files(
            root,
            &files_vec,
            sources,
            &project_paths,
            session,
            defer_suppression,
        )?;
        for mut finding in native.unknown {
            finding.message = rule.with_message(finding.message);
            diagnostics.unanalyzable(policy, finding);
        }
        native_by_rule.push((native.entries, files_vec, native.incomplete));
    }
    let mut report = groups::Report::new(defer_suppression, identities);
    for (&rule, (native_owned, files_vec, incomplete)) in
        applications.iter().zip(&mut native_by_rule)
    {
        let project_paths = project_paths::ProjectPaths::for_applications(root, config, [rule]);
        let mut members = Vec::new();
        for path in files_vec.iter() {
            if no_mistakes_rules_testing::test_no_duplicate_bodies::native::is_native_test_source(
                path,
            ) {
                continue;
            }
            let file = relative_slash_path(root, path);
            let suppression = sources.suppressions_for_path(path);
            let disabled = |line| {
                suppression
                    .as_ref()
                    .is_some_and(|index| index.matching(RULE_ID, line, true).is_some())
            };
            let prepared = facts.and_then(|facts| facts.ts.get(path));
            let Some(bodies) = prepared.and_then(|facts| facts.test_bodies.as_deref()) else {
                if !disabled(None) {
                    let reason = prepared
                        .and_then(|facts| facts.parse_error.as_deref())
                        .unwrap_or("prepared test body facts are unavailable");
                    native::record_failure(&file, reason, session, incomplete)?;
                }
                continue;
            };
            let location = native::project_location(&project_paths, path);
            let file: Arc<str> = file.into();
            members.extend(bodies.iter().map(|body| groups::Member {
                file: Arc::clone(&file),
                location: location.clone(),
                body,
                suppressed: disabled(body.line.try_into().ok()),
            }));
        }
        for (file, location, bodies) in native_owned.iter() {
            let full_path = no_mistakes_invocation::RepoPath::resolve_os_path(root, file.as_ref());
            let suppression = sources.suppressions_for_path(&full_path);
            let disabled = |line| {
                suppression
                    .as_ref()
                    .is_some_and(|index| index.matching(RULE_ID, line, true).is_some())
            };
            members.extend(bodies.iter().map(|body| groups::Member {
                file: Arc::clone(file),
                location: location.clone(),
                body,
                suppressed: disabled(body.line.try_into().ok()),
            }));
        }
        if let Some(session) = session.filter(|_| *incomplete) {
            for path in files_vec.iter() {
                session.record_check_file_analysis_gap(RULE_ID, path);
            }
        }
        report.collect(&members, rule.message.as_deref());
    }
    diagnostics.findings.extend(report.finish());
    Ok(sorted(diagnostics))
}
