use super::{ComponentFacts, HashMap, HashSet, Path, PathBuf, Result};

pub(super) type ParseErrors<'a> = HashMap<PathBuf, &'a String>;

/// The parse errors below `facts`. The components come from the linked cache,
/// because shared facts hold them without their children.
pub(super) fn child_failures<'a>(
    facts: &ComponentFacts,
    root: &Path,
    file_cache: &HashMap<PathBuf, std::sync::Arc<Vec<ComponentFacts>>>,
    child_path_index: &HashMap<String, PathBuf>,
    parse_errors: &ParseErrors<'a>,
) -> Vec<(PathBuf, &'a str)> {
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
        if let Some(error) = parse_errors.get(&path) {
            failures.push((path, error.as_str()));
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
    failures: &[(PathBuf, &str)],
) -> Result<bool> {
    for (file, message) in failures {
        match session {
            Some(session) if session.partial_checks_enabled() => {
                session.record_check_failure(crate::codebase::check_outcome::CheckFailure {
                    consumer: "assert-no-fetch".into(),
                    file: Some(file.clone()),
                    property: None,
                    message: format!("failed to parse {}: {message}", file.display()),
                });
            }
            _ => anyhow::bail!("failed to parse {}: {message}", file.display()),
        }
    }
    Ok(failures.is_empty())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
