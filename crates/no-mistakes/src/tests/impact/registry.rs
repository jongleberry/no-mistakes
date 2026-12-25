use super::{
    relative_path, DepGraph, EdgeKind, Glob, GlobSet, GlobSetBuilder, HashSet, NodeId, Path,
    Warning,
};
use no_mistakes_rule_kernel::paths::without_dot_slash;

/// Compile the opt-in registry glob list. Returns `None` when unconfigured or
/// when every pattern is malformed. Malformed patterns are skipped so a single
/// bad glob does not silently disable registry hints for the valid ones, and the
/// impact query never fails on a bad glob.
pub(super) fn compile_registry_globset(patterns: &[String]) -> Option<GlobSet> {
    if patterns.is_empty() {
        return None;
    }
    let mut builder = GlobSetBuilder::new();
    let mut has_valid = false;
    for pattern in patterns {
        if let Ok(glob) = Glob::new(without_dot_slash(pattern)) {
            builder.add(glob);
            has_valid = true;
        }
    }
    has_valid.then(|| builder.build().ok()).flatten()
}

/// Emit a hint for each direct dependent of `target` whose file matches a
/// configured registry glob. Deduped per (target, registry) pair so each
/// changed file gets its own reminder for each registry it appears in.
pub(super) fn push_registry_hints(
    graph: &DepGraph,
    target: &Path,
    root: &Path,
    registry_set: &GlobSet,
    warnings: &mut Vec<Warning>,
    registry_seen: &mut HashSet<(String, String)>,
) {
    let Some(dependents) = graph.dependents_of_node(&NodeId::file(target)) else {
        return;
    };
    let target_rel = relative_path(root, target);
    for (dependent, kind) in dependents {
        // Type-only references and `require.resolve` lookups do not register a
        // runtime entry, so they must not produce registry hints.
        if !is_runtime_registration_edge(kind) {
            continue;
        }
        if let NodeId::File(dep_path) = dependent {
            let registry_rel = relative_path(root, dep_path);
            if registry_set.is_match(&registry_rel)
                && registry_seen.insert((target_rel.clone(), registry_rel.clone()))
            {
                warnings.push(Warning {
                    r#type: "registry-hint".to_string(),
                    message: format!(
                        "`{}` is registered in `{}`; verify the registry entry is up to date",
                        target_rel, registry_rel
                    ),
                    file: registry_rel,
                    line: None,
                });
            }
        }
    }
}

pub(super) fn is_runtime_registration_edge(kind: &EdgeKind) -> bool {
    !matches!(
        kind,
        EdgeKind::TypeImport | EdgeKind::WorkspaceTypeImport | EdgeKind::RequireResolve
    )
}
