use super::super::skips::additional;
use super::{baseline, project_paths, swift, RULE_ID};
use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_outcome::{CheckFailure, CheckInputFailure};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::suppression::SuppressionIndex;
use no_mistakes_rules_testing::test_no_duplicate_bodies::{native, TestBody};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) type NativeEntry = (
    Arc<str>,
    Option<Arc<baseline::ProjectLocation>>,
    Vec<TestBody>,
);

pub(super) fn project_location(
    project_paths: &project_paths::ProjectPaths,
    path: &Path,
) -> Option<Arc<baseline::ProjectLocation>> {
    project_paths.external(path).map(|path| {
        Arc::new(baseline::ProjectLocation {
            display: path.display(),
            key: path.key(),
            root: path.root().to_path_buf(),
        })
    })
}

pub(super) fn record_failure(
    file: &str,
    reason: &str,
    session: Option<&AnalysisSession>,
    incomplete: &mut bool,
) -> Result<()> {
    let message = no_mistakes_rule_kernel::syntax::unparsed_file_message(
        reason,
        &format!("{RULE_ID} can compare its tests"),
    );
    if let Some(session) = session.filter(|session| session.partial_checks_enabled()) {
        *incomplete = true;
        session.record_check_failure(CheckFailure {
            consumer: RULE_ID.into(),
            file: Some(PathBuf::from(file)),
            property: None,
            message,
        });
        Ok(())
    } else {
        Err(CheckInputFailure::source(file.to_owned(), message).into())
    }
}

#[derive(Default)]
pub(super) struct NativeFiles {
    pub(super) entries: Vec<NativeEntry>,
    /// Types and test bodies that could not be judged, excluding suppressed
    /// diagnostics unless suppression is deferred.
    pub(super) unknown: Vec<RuleFinding>,
    pub(super) incomplete: bool,
}

pub(super) fn collect_files(
    python_bases: &[String],
    root: &Path,
    files: &[PathBuf],
    sources: &SourceStore,
    project_paths: &project_paths::ProjectPaths,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<NativeFiles> {
    let bases = additional::Bases::new(root, files, sources, python_bases, true);
    let mut swift = swift::judge(root, files, sources);
    let mut collected = NativeFiles::default();
    for path in files
        .iter()
        .filter(|path| native::is_native_test_source(path))
    {
        let file = relative_slash_path(root, path);
        let suppression = sources.suppressions_for_path(path);
        let disabled = |line| {
            suppression
                .as_ref()
                .is_some_and(|index| index.matching(RULE_ID, line, true).is_some())
        };
        let judged = swift.remove(path).or_else(|| {
            additional::supports(path).then(|| {
                additional::collect(&bases, path, sources).map(|cases| cases.judged(&file, RULE_ID))
            })
        });
        let parsed = match judged {
            Some(judged) => judged.map(|judged| {
                collected
                    .unknown
                    .extend(judged.unknown.into_iter().filter(|finding| {
                        defer_suppression || !disabled(finding.line.try_into().ok())
                    }));
                judged.bodies
            }),
            None => sources
                .read_path(path)
                .map_err(|err| err.to_string())
                .and_then(|source| native::collect(path, &source)),
        };
        match parsed {
            Ok(bodies) => collected.entries.push((
                Arc::from(file),
                project_location(project_paths, path),
                bodies,
            )),
            Err(_) if disabled(None) => {}
            Err(reason) => record_failure(&file, &reason, session, &mut collected.incomplete)?,
        }
    }
    Ok(collected)
}
