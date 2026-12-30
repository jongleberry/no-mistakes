use std::path::Path;

#[derive(Default)]
pub(super) struct Scripts {
    pub(super) resolved: Vec<PathBuf>,
    pub(super) missing: Vec<(PathBuf, String)>,
}

enum Script {
    Local(PathBuf),
    Missing(PathBuf),
    Browser,
}

// Both the full graph and the demand-driven walk resolve against their
// existing inventory. A web-root URL only counts if it names a local source.
fn script_target(
    root: &Path,
    owner: &Path,
    spec: &str,
    inventory: &GraphFiles,
    resolver: &dyn ImportResolution,
) -> Script {
    use crate::codebase::ts_resolver::normalize_path;
    use no_mistakes_invocation::RepoPath;
    let web_root = spec.strip_prefix('/');
    let target = match web_root {
        Some(relative) => normalize_path(&RepoPath::resolve_os_path(root, relative)),
        None => resolver.resolve(spec, owner).unwrap_or_else(|| {
            let dir = owner.parent().unwrap_or(root);
            normalize_path(&RepoPath::resolve_os_path(dir, spec))
        }),
    };
    // A directory link can name a visible source under a different path.
    if let Some(visible) = inventory.visible_path(&target).filter(|p| {
        p.starts_with(root) && crate::codebase::dependencies::extract::is_indexable(p)
    }) {
        Script::Local(visible.to_owned())
    } else if web_root.is_some() {
        Script::Browser
    } else {
        Script::Missing(target)
    }
}

pub(super) fn resolve_scripts(
    diagnostics: &mut GraphFactDiagnostics,
    path: &Path,
    file_facts: &crate::codebase::ts_source::facts::TsFileFacts,
    root: &Path,
    inventory: &GraphFiles,
    resolver: &dyn ImportResolution,
) {
    if !crate::codebase::ts_source::is_component(path) {
        return;
    }
    // Inline scripts execute on import even when no external edge exists.
    let scripts = Scripts::resolve(root, path, file_facts, inventory, resolver);
    diagnostics
        .component_scripts
        .insert(path.to_owned(), scripts);
}

impl Scripts {
    pub(super) fn resolve(
        root: &Path,
        path: &Path,
        facts: &crate::codebase::ts_source::facts::TsFileFacts,
        inventory: &GraphFiles,
        resolver: &dyn ImportResolution,
    ) -> Self {
        let mut scripts = Self::default();
        for spec in &facts.component_scripts {
            match script_target(root, path, spec, inventory, resolver) {
                Script::Local(target) => scripts.resolved.push(target),
                Script::Missing(target) => scripts.missing.push((
                    target,
                    format!("cannot resolve external component script {spec}"),
                )),
                Script::Browser => {}
            }
        }
        scripts
    }
}

impl super::DepGraph {
    /// Owner controls reach. The optional source controls external script scope.
    pub fn component_script_gaps(&self, imports: bool) -> Vec<(&Path, Option<&Path>, &str)> {
        let mut gaps: Vec<_> = self
            .component_resource_gaps
            .iter()
            .map(|(path, reason)| (path.as_path(), None, reason.as_str()))
            .collect();
        if imports {
            for (owner, scripts) in &self.component_scripts {
                for (path, reason) in &scripts.missing {
                    gaps.push((owner.as_path(), Some(path.as_path()), reason.as_str()));
                }
                for script in &scripts.resolved {
                    if let Some(reason) = self.parse_error(script) {
                        gaps.push((owner.as_path(), Some(script.as_path()), reason));
                    }
                }
            }
        }
        gaps.sort_unstable();
        gaps.dedup();
        gaps
    }
}

pub(super) fn add_script_edges(
    diagnostics: &GraphFactDiagnostics,
    forward: &mut EdgeMap,
    roles: &mut super::EdgeRoles,
) {
    use super::{merge_edge_role, EdgeKind, ImportRoles, NodeId};
    for (owner, scripts) in &diagnostics.component_scripts {
        let from = NodeId::file(owner);
        for script in &scripts.resolved {
            let to = NodeId::file(script);
            merge_edge_role(roles, &from, &to, EdgeKind::Import, ImportRoles::RUNTIME);
            forward.entry(from.clone()).or_default().push((to, EdgeKind::Import));
        }
    }
}
