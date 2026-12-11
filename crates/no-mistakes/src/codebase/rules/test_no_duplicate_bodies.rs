use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::check_outcome::{CheckFailure, CheckInputFailure};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(crate) mod baseline;
mod extract;
mod groups;
pub(crate) mod project_paths;
mod registrations;
pub(crate) use extract::{collect, TestBody};

pub const RULE_ID: &str = "test-no-duplicate-bodies";

fn selected(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<PathBuf>> {
    anyhow::ensure!(
        !rule.include.is_empty(),
        "{RULE_ID} requires a rule-level include listing the test files to compare"
    );
    super::selected_rule_files_matching_with_sources(
        root,
        config,
        rule,
        files,
        sources,
        super::complexity::is_ts_source,
    )
}

#[doc(hidden)]
pub fn required_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Arc<BTreeSet<PathBuf>>> {
    let mut paths = BTreeSet::new();
    for rule in config.rule_applications(RULE_ID) {
        paths.extend(selected(root, config, rule, files, sources)?);
    }
    Ok(Arc::new(paths))
}

pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(files);
    let test_body_paths = required_files(root, config, files, &sources)?;
    crate::ast::with_request_parse_cache(|| {
        crate::ast::with_token_paths(Arc::clone(&test_body_paths), || {
            sources.prepare_duplicate_body_suppressions(test_body_paths.iter(), None);
            let facts = crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
                root,
                test_body_paths.iter().cloned().collect(),
                Vec::new(),
                CheckFactPlan {
                    test_body_paths,
                    ..Default::default()
                },
                None,
                Arc::clone(&sources),
            );
            check_prepared(root, config, files, Some(&facts), &sources, None, false)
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
    let identities = facts
        .filter(|_| defer_suppression && config.rule_is_advisory(RULE_ID))
        .and_then(|facts| facts.duplicate_body_identities.as_deref());
    super::run_rule_applications(config, RULE_ID, |rule| {
        let files = selected(root, config, rule, files, sources)?;
        let project_paths = project_paths::ProjectPaths::for_applications(root, config, [rule]);
        let mut members = Vec::new();
        let mut incomplete = false;
        for path in &files {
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
                    let message =
                        format!("{reason}. Repair this file so {RULE_ID} can compare its tests.");
                    if let Some(session) =
                        session.filter(|session| session.partial_checks_enabled())
                    {
                        incomplete = true;
                        session.record_check_failure(CheckFailure {
                            consumer: RULE_ID.into(),
                            file: Some(PathBuf::from(&file)),
                            property: None,
                            message,
                        });
                    } else {
                        return Err(CheckInputFailure::source(file, message).into());
                    }
                }
                continue;
            };
            let location = project_paths.external(path).map(|path| {
                Arc::new(baseline::ProjectLocation {
                    display: path.display(),
                    key: path.key(),
                    root: path.root().to_path_buf(),
                })
            });
            let file: Arc<str> = file.into();
            members.extend(bodies.iter().map(|body| groups::Member {
                file: Arc::clone(&file),
                location: location.clone(),
                body,
                suppressed: disabled(body.line.try_into().ok()),
            }));
        }
        if let Some(session) = session.filter(|_| incomplete) {
            for path in &files {
                session.record_check_file_analysis_gap(RULE_ID, path);
            }
        }
        Ok(groups::findings(
            &members,
            rule.message.as_deref(),
            defer_suppression,
            identities,
        ))
    })
}
