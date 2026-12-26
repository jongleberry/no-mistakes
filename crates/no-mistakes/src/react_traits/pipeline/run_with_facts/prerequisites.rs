use super::{ComponentFacts, HashMap, HashSet, Path, PathBuf, Result};
use no_mistakes_ts_facts::unread::Unread;

/// The unread files below `facts`. The components come from the linked cache,
/// because shared facts hold them without their children.
pub(super) fn child_failures<'a>(
    facts: &ComponentFacts,
    root: &Path,
    file_cache: &HashMap<PathBuf, std::sync::Arc<Vec<ComponentFacts>>>,
    child_path_index: &HashMap<String, PathBuf>,
    unread: &'a HashMap<PathBuf, Unread>,
) -> Vec<(PathBuf, &'a Unread)> {
    let mut failures = Vec::new();
    let mut pending = facts.children.iter().collect::<Vec<_>>();
    let mut seen = HashSet::new();
    while let Some(child) = pending.pop() {
        let path = crate::codebase::ts_source::normalize_discovery_path(
            &no_mistakes_invocation::RepoPath::resolve_os_path(root, &child.file),
        );
        if !seen.insert((path.clone(), child.name.as_str())) {
            continue;
        }
        if let Some(failure) = unread.get(&path) {
            failures.push((path, failure));
            continue;
        }
        let component = super::lookup_child_component(child, file_cache, child_path_index);
        if let Some(component) = component {
            pending.extend(component.children.iter());
        }
    }
    failures.sort();
    failures.dedup();
    failures
}

pub(super) fn accept(
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    failures: &[(PathBuf, &Unread)],
) -> Result<bool> {
    for (file, failure) in failures {
        let message = failure.message();
        record_gap(
            session,
            file.clone(),
            no_mistakes_ts_facts::syntax_error::located(file.display(), message),
        )?;
    }
    Ok(failures.is_empty())
}

pub(super) fn record_gap(
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    file: PathBuf,
    message: String,
) -> Result<()> {
    let Some(session) = session.filter(|session| session.partial_checks_enabled()) else {
        anyhow::bail!(message);
    };
    session.record_check_failure(crate::codebase::check_outcome::CheckFailure {
        consumer: "assert-no-fetch".into(),
        file: Some(file),
        property: None,
        message,
    });
    Ok(())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
