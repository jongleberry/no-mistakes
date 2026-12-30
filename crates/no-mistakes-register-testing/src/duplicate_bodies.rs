use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::{CheckFactMap, PathMembership};
use no_mistakes_core::codebase::rules::analysis_policy::unanalyzable_or_advise;
use no_mistakes_core::codebase::rules::rule_set::TestNoDuplicateBodiesRule;
use no_mistakes_core::codebase::rules::test_no_duplicate_bodies::{project_paths, selection};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::file_diagnostics::{sorted, AnalysisDiagnostics};
use no_mistakes_rule_kernel::suppression::SuppressionIndex;
use no_mistakes_rules_testing::test_no_duplicate_bodies::{baseline, groups, RULE_ID};
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod native;
mod swift;

pub(super) const RULE: TestNoDuplicateBodiesRule = TestNoDuplicateBodiesRule {
    diagnostics_prepared,
    collect_test_bodies: no_mistakes_rules_testing::test_no_duplicate_bodies::collect,
};

fn diagnostics_prepared(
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
        let options: no_mistakes_rules_testing::test_no_duplicate_bodies::Options =
            rule.try_rule_options()?;
        let native = native::collect_files(
            &options.python_test_bases,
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
    let (findings, exact_groups) = report.finish_with_exact_groups();
    if let Some(session) = session {
        session.set_duplicate_body_exact_groups(exact_groups, config.rule_is_advisory(RULE_ID));
    }
    diagnostics.findings.extend(findings);
    Ok(sorted(diagnostics))
}
