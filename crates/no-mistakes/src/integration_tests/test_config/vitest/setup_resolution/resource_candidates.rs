use crate::codebase::ts_resources::{ResourceCallKind, ResourcePath, ResourcePathBase};
use oxc_ast::ast::Program;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Keep literal resource reads from a resolved setup as deletion triggers.
/// The graph cannot recreate an edge when the resource itself is gone.
pub(super) fn paths(
    program: &Program<'_>,
    source: &str,
    project_root: &Path,
    setup_path: &Path,
) -> BTreeSet<PathBuf> {
    crate::codebase::ts_resources::extract(program, source)
        .calls
        .into_iter()
        .filter(|call| {
            matches!(
                call.kind,
                ResourceCallKind::ReadFile | ResourceCallKind::ReadFileSync
            )
        })
        .flat_map(|call| {
            // A deleted file may have shadowed any later search candidate.
            let mut candidates = call.path.include_paths().collect::<Vec<_>>();
            candidates.push(call.path);
            candidates
        })
        .map(|path| resolve(project_root, setup_path, path))
        .filter(|candidate| candidate.starts_with(project_root))
        .collect()
}

fn resolve(project_root: &Path, setup_path: &Path, path: ResourcePath) -> PathBuf {
    let base = match path.base {
        ResourcePathBase::AnalysisRoot | ResourcePathBase::IncludeDirs(_) => project_root,
        ResourcePathBase::SourceModule => setup_path.parent().unwrap_or(project_root),
    };
    let portable = no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(&path.value));
    crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(
        base,
        Path::new(&portable),
    ))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
