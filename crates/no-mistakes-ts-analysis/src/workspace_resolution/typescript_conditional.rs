// A missing file lets the next candidate win. In a condition object a block
// ends collection without erasing earlier candidates. Our array collector
// tries later alternatives even after a blocked element.
#[derive(Default)]
struct TypescriptTargets {
    candidates: Vec<String>,
    blocked: bool,
}

fn typescript_conditional_subpaths(
    exports: &serde_json::Value,
    subpath: &str,
    internal: bool,
    request: &TypeScriptLoad<'_>,
    compiler: &mut CompilerConditions<'_>,
) -> Option<TypescriptTargets> {
    let (value, capture) = matching_subpath(exports, subpath)?;
    let targets = typescript_conditional_candidates(value, internal, request, compiler);
    Some(map_typescript_targets(targets, |target| {
        mapped_path(target, capture)
    }))
}

fn typescript_conditional_root(
    value: &serde_json::Value,
    internal: bool,
    request: &TypeScriptLoad<'_>,
    compiler: &mut CompilerConditions<'_>,
) -> TypescriptTargets {
    let targets = typescript_conditional_candidates(value, internal, request, compiler);
    map_typescript_targets(targets, target_path)
}

// Selection precedes URL-to-file conversion: a malformed target fails hard
// instead of retrying another condition or array alternative.
fn map_typescript_targets(
    targets: TypescriptTargets,
    convert: impl Fn(&str) -> Option<String>,
) -> TypescriptTargets {
    let mut result = TypescriptTargets { blocked: targets.blocked, candidates: Vec::new() };
    for candidate in targets.candidates {
        let Some(path) = convert(&candidate) else {
            result.blocked = true;
            break;
        };
        result.candidates.push(path);
    }
    result
}

fn typescript_condition_matches(
    key: &str,
    load: WorkspaceLoadKind,
    mode: TypeScriptResolutionMode,
    conditions: &[String],
) -> bool {
    let operation = match load {
        WorkspaceLoadKind::Require => "require",
        WorkspaceLoadKind::Import | WorkspaceLoadKind::Type => "import",
    };
    matches!(key, "types" | "default")
        || key == operation
        || (key == "node" && mode.node_condition())
        || conditions.iter().any(|condition| condition == key)
}

fn typescript_conditional_candidates(
    value: &serde_json::Value,
    internal: bool,
    request: &TypeScriptLoad<'_>,
    compiler: &mut CompilerConditions<'_>,
) -> TypescriptTargets {
    let mut result = TypescriptTargets::default();
    match value {
        serde_json::Value::String(path) if valid_target(path, internal) => {
            result.candidates.push(path.clone());
        }
        serde_json::Value::Array(items) if !items.is_empty() => {
            for item in items {
                let found = typescript_conditional_candidates(item, internal, request, compiler);
                result.blocked |= found.blocked;
                result.candidates.extend(found.candidates);
            }
            result.blocked &= result.candidates.is_empty();
        }
        serde_json::Value::Object(map) => {
            for (key, item) in map {
                if typescript_condition_matches(key, request.kind, request.mode, request.conditions)
                    || compiler.matches(key)
                {
                    let found = typescript_conditional_candidates(item, internal, request, compiler);
                    result.candidates.extend(found.candidates);
                    if found.blocked {
                        result.blocked = true;
                        break;
                    }
                }
            }
        }
        _ => result.blocked = true,
    }
    result
}

fn resolve_typescript_candidates(
    package_dir: &Path,
    candidates: &[String],
    visible: &dyn VisiblePathLookup,
    redirect: impl FnOnce() -> Option<PathBuf>,
) -> Option<PathBuf> {
    let local = |pass| candidates.iter().find_map(|target| {
        resolve_typescript_export_target(&package_dir.join(target), visible, pass)
    });
    if let Some(file) = local(FilePass::Types) {
        return Some(file);
    }
    let redirected = redirect();
    if redirected.as_deref().is_some_and(|path| !is_javascript_target(path)) {
        return redirected;
    }
    local(FilePass::JavaScript).or(redirected)
}
