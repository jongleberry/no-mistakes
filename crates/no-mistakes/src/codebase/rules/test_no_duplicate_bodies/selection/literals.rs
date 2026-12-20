use super::{BTreeSet, Path, PathBuf, Result, RuleDef, VisiblePathSnapshot, RULE_ID};
use crate::codebase::check_facts::PathMembership;
use crate::codebase::rules::allow_audit::is_literal_file;
use no_mistakes_invocation::RepoPath;

pub(super) fn complete(
    root: &Path,
    rule: &RuleDef,
    roots: &[PathBuf],
    in_scope: &dyn Fn(&Path) -> bool,
    paths: &mut Vec<PathBuf>,
    snapshot: &VisiblePathSnapshot,
    purpose: super::Purpose<'_>,
) -> Result<()> {
    // Only the requesting application can see files from these Git projects.
    let mut extra = Vec::new();
    for project in roots {
        snapshot.extend_nested_project_files(project, &mut extra);
    }
    let mut extra: BTreeSet<_> = extra.into_iter().filter(|path| in_scope(path)).collect();
    let mut selected = None;
    for literal in rule.include.iter().filter(|s| is_literal_file(s)) {
        // A match relative to the request or any selected project suffices.
        let mut active = false;
        let mut present = false;
        for base in std::iter::once(root).chain(roots.iter().map(PathBuf::as_path)) {
            let path = RepoPath::resolve_os_path(base, literal);
            if !in_scope(&path) {
                continue;
            }
            active = true;
            if selected
                .get_or_insert_with(|| PathMembership::new(paths))
                .contains(&path)
                || extra.contains(&path)
            {
                present = true;
            } else if snapshot.nested_file_visible(root, &path) {
                extra.insert(path);
                present = true;
            }
        }
        // Only execution requires active literals. The exclusion audit needs
        // all visible candidates even when an excluded literal is absent.
        anyhow::ensure!(
            matches!(purpose, super::Purpose::Audit) || !active || present,
            "{RULE_ID} include {literal:?} matches no visible test file. Update or remove the path, or use a glob if an empty match is intentional."
        );
    }
    if !extra.is_empty() {
        if let super::Purpose::Execute(nested) = purpose {
            nested.extend(extra.iter().cloned());
        }
        paths.extend(extra);
        paths.sort();
        paths.dedup();
    }
    Ok(())
}
