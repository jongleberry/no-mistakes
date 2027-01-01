const HTTP_VERBS: &[&str] = &[
    "get", "post", "put", "patch", "delete", "head", "options", "all",
];

/// A backend route registration extracted with its HTTP verb metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendRoute {
    pub route: String,
    pub method: String,
    pub line: u32,
    pub implicit_head: bool,
}

/// Scan `source` for `<object>.route('<literal>').<method>(...)` chains.
/// Returns `(pattern, line_number)` pairs.
pub fn extract_backend_routes(source: &str, register_object: &str) -> Vec<(String, u32)> {
    let allocator = Allocator::default();
    let source_type = SourceType::ts();
    let ret = no_mistakes_ts_facts::ast::parse(
        std::path::Path::new("backend-routes.ts"),
        &allocator,
        source,
        source_type,
    );
    extract_backend_routes_from_program(&ret.program, source, register_object)
}

pub fn extract_backend_routes_from_program(
    program: &Program<'_>,
    source: &str,
    register_object: &str,
) -> Vec<(String, u32)> {
    extract_backend_routes_with_semantic(program, source, register_object, None)
}

pub fn extract_backend_routes_with_semantic(
    program: &Program<'_>,
    source: &str,
    register_object: &str,
    semantic: Option<&oxc_semantic::Semantic<'_>>,
) -> Vec<(String, u32)> {
    extract_backend_routes_with_methods_and_semantic(program, source, register_object, semantic)
        .into_iter()
        .map(|entry| (entry.route, entry.line))
        .collect()
}

pub fn extract_backend_routes_with_methods_and_semantic(
    program: &Program<'_>,
    source: &str,
    register_object: &str,
    semantic: Option<&oxc_semantic::Semantic<'_>>,
) -> Vec<BackendRoute> {
    let mut visitor = BackendRouteVisitor {
        source,
        register_object,
        in_scope: true,
        express_receivers: express::receivers(program, register_object, semantic),
        global_this_visible: true,
        const_strings: Rc::default(),
        results: Vec::new(),
    };
    visitor.visit_program(program);
    visitor.results
}

fn clear_params_const_strings(
    params: &oxc_ast::ast::FormalParameters,
    const_strings: &mut Rc<HashMap<String, String>>,
) {
    for param in &params.items {
        clear_binding_pattern_names(&param.pattern, const_strings);
    }
    if let Some(rest) = &params.rest {
        clear_binding_pattern_names(&rest.rest.argument, const_strings);
    }
}

fn clear_binding_pattern_names(
    pattern: &BindingPattern,
    const_strings: &mut Rc<HashMap<String, String>>,
) {
    for name in crate::ts_resources::bindings::binding_names(pattern) {
        set_const_string(const_strings, &name, None);
    }
}

/// Write to the shared map only when the write changes it.
fn set_const_string(
    const_strings: &mut Rc<HashMap<String, String>>,
    name: &str,
    value: Option<String>,
) {
    if const_strings.get(name) == value.as_ref() {
        return;
    }
    let const_strings = Rc::make_mut(const_strings);
    match value {
        Some(value) => const_strings.insert(name.to_string(), value),
        None => const_strings.remove(name),
    };
}

/// Scan all `.mts`/`.ts` files under `dir` for backend route definitions using
/// `register_object` as the chain object. Returns `(file, pattern)` pairs.
///
/// Requires `crate::hooks::register_hooks` for path discovery; standalone callers
/// without hooks should pass discovered paths to `collect_backend_routes_from_files`.
pub fn collect_backend_routes_in_dir(
    dir: &std::path::Path,
    register_object: &str,
    pattern_globset: &globset::GlobSet,
) -> Vec<(PathBuf, String)> {
    let files: Vec<PathBuf> = crate::hooks::discover_visible_paths(dir)
        .into_iter()
        .filter(|path| {
            path.strip_prefix(dir)
                .ok()
                .and_then(std::path::Path::parent)
                .is_none_or(|parent| {
                    parent.components().all(|component| {
                        !crate::text::is_skipped_dir(
                            component.as_os_str().to_str().unwrap_or_default(),
                        )
                    })
                })
        })
        .collect();
    collect_backend_routes_from_files(dir, &files, register_object, pattern_globset)
}

/// Collect backend route definitions from an already-discovered file list.
pub fn collect_backend_routes_from_files(
    root: &std::path::Path,
    files: &[PathBuf],
    register_object: &str,
    pattern_globset: &globset::GlobSet,
) -> Vec<(PathBuf, String)> {
    let mut results = Vec::new();

    for path in files {
        if !path.is_file() {
            continue;
        }
        let rel = match path.strip_prefix(root) {
            Ok(r) => r,
            Err(_) => continue,
        };
        if !pattern_globset.is_match(rel) {
            continue;
        }
        let source = std::fs::read_to_string(path).unwrap_or_default();
        for (route, _line) in extract_backend_routes(&source, register_object) {
            results.push((path.clone(), route));
        }
    }

    results
}
