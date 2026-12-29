// TypeScript falls through to the next condition or array alternative when a
// selected target does not exist on disk, so conditional resolution collects
// every matching candidate in order and the caller picks the first that
// resolves to a real file. A null or malformed target is not a missing file:
// it blocks resolution outright, and neither a later condition nor the
// unbuilt-package entry may rescue it.

enum TypescriptTargets {
    Candidates(Vec<String>),
    Blocked,
    Unmatched,
}

fn typescript_conditional_subpaths(
    exports: &serde_json::Value,
    subpath: &str,
    internal: bool,
    load: WorkspaceLoadKind,
    mode: TypeScriptResolutionMode,
    conditions: &[String],
) -> Option<TypescriptTargets> {
    let (value, capture) = matching_subpath(exports, subpath)?;
    let targets = typescript_conditional_candidates(value, internal, load, mode, conditions);
    Some(map_typescript_targets(targets, |target| {
        mapped_path(target, capture)
    }))
}

fn typescript_conditional_root(
    value: &serde_json::Value,
    internal: bool,
    load: WorkspaceLoadKind,
    mode: TypeScriptResolutionMode,
    conditions: &[String],
) -> TypescriptTargets {
    let targets = typescript_conditional_candidates(value, internal, load, mode, conditions);
    map_typescript_targets(targets, |target| target_path(target))
}

// Selection precedes URL-to-file conversion: a malformed target fails hard
// instead of retrying another condition or array alternative.
fn map_typescript_targets(
    targets: TypescriptTargets,
    convert: impl Fn(&str) -> Option<String>,
) -> TypescriptTargets {
    match targets {
        TypescriptTargets::Candidates(candidates) => {
            let mut mapped = Vec::new();
            for candidate in candidates {
                let Some(path) = convert(&candidate) else {
                    return TypescriptTargets::Blocked;
                };
                mapped.push(path);
            }
            if mapped.is_empty() {
                TypescriptTargets::Unmatched
            } else {
                TypescriptTargets::Candidates(mapped)
            }
        }
        blocked_or_unmatched => blocked_or_unmatched,
    }
}

fn typescript_conditional_candidates(
    value: &serde_json::Value,
    internal: bool,
    load: WorkspaceLoadKind,
    mode: TypeScriptResolutionMode,
    conditions: &[String],
) -> TypescriptTargets {
    use TypescriptTargets::{Blocked, Candidates, Unmatched};
    match value {
        serde_json::Value::String(path) if valid_target(path, internal) => {
            Candidates(vec![path.clone()])
        }
        serde_json::Value::String(_) | serde_json::Value::Null => Blocked,
        serde_json::Value::Array(items) if items.is_empty() => Blocked,
        serde_json::Value::Array(items) => {
            let mut candidates = Vec::new();
            let mut weakly_blocked = false;
            for item in items {
                match typescript_conditional_candidates(item, internal, load, mode, conditions) {
                    Candidates(mut found) => candidates.append(&mut found),
                    Blocked => weakly_blocked = true,
                    Unmatched => {}
                }
            }
            if !candidates.is_empty() {
                Candidates(candidates)
            } else if weakly_blocked {
                Blocked
            } else {
                Unmatched
            }
        }
        serde_json::Value::Object(map) => {
            let mut candidates = Vec::new();
            for (key, item) in map {
                let operation = match load {
                    WorkspaceLoadKind::Require => key == "require",
                    WorkspaceLoadKind::Import | WorkspaceLoadKind::Type => key == "import",
                };
                // The node-family conditions apply unconditionally, matching
                // the runtime loader: resolve-check and the graph model the
                // modules a runner can load, and a workspace package is
                // consumed through Node or a bundler that honors them.
                let applies = key == "types"
                    || key == "default"
                    || operation
                    || matches!(key.as_str(), "node" | "node-addons" | "module-sync")
                    || conditions.contains(key);
                if applies {
                    match typescript_conditional_candidates(
                        item, internal, load, mode, conditions,
                    ) {
                        Candidates(mut found) => candidates.append(&mut found),
                        Blocked => return Blocked,
                        Unmatched => {}
                    }
                }
            }
            if candidates.is_empty() {
                Unmatched
            } else {
                Candidates(candidates)
            }
        }
        _ => Blocked,
    }
}

fn resolve_typescript_candidates(
    package_dir: &Path,
    candidates: &[impl AsRef<str>],
    visible: &dyn VisiblePathLookup,
) -> Option<PathBuf> {
    candidates.iter().find_map(|target| {
        resolve_typescript_export_target(&package_dir.join(target.as_ref()), visible)
    })
}
