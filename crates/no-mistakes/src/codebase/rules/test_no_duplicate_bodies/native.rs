use super::{baseline, project_paths, RULE_ID};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_outcome::{CheckFailure, CheckInputFailure};
use crate::codebase::ts_source::SourceStore;
use anyhow::Result;
use no_mistakes_rules_testing::test_no_duplicate_bodies::{native, TestBody};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) type NativeEntry = (Arc<str>, Option<Arc<baseline::ProjectLocation>>, Vec<TestBody>);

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
    let message = no_mistakes_rule_kernel::syntax::unparsed_file_message(reason, &format!("{RULE_ID} can compare its tests"));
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

pub(super) fn collect_native_file(
    path: &Path,
    file: &str,
    sources: &SourceStore,
    project_paths: &project_paths::ProjectPaths,
    disabled: impl Fn(Option<u32>) -> bool,
    session: Option<&AnalysisSession>,
    incomplete: &mut bool,
) -> Result<Option<NativeEntry>> {
    let parsed = sources
        .read_path(path)
        .map_err(|err| err.to_string())
        .and_then(|src| native::collect(path, &src));
    match parsed {
        Ok(bodies) => Ok(Some((
            Arc::from(file),
            project_location(project_paths, path),
            bodies,
        ))),
        Err(reason) => {
            if !disabled(None) {
                record_failure(file, &reason, session, incomplete)?;
            }
            Ok(None)
        }
    }
}
