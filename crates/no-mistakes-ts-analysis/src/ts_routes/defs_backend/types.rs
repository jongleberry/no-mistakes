const HTTP_VERBS: &[&str] = &["get", "post", "put", "patch", "delete", "head", "options"];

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
    let mut results = Vec::new();
    let mut const_strings = HashMap::new();

    for stmt in &program.body {
        collect_from_statement(
            stmt,
            source,
            register_object,
            true,
            &mut const_strings,
            &mut results,
        );
    }

    results
}

fn collect_from_function_body(
    func: &oxc_ast::ast::Function,
    source: &str,
    register_object: &str,
    register_object_in_scope: bool,
    const_strings: &HashMap<String, String>,
    results: &mut Vec<(String, u32)>,
) {
    let Some(body) = &func.body else {
        return;
    };
    let in_scope = register_object_in_scope
        && !function_name_shadows_name(func, register_object)
        && !params_shadow_name(&func.params, register_object)
        && !statements_shadow_name(&body.statements, register_object);
    let mut fn_consts = const_strings.clone();
    if let Some(id) = &func.id {
        fn_consts.remove(id.name.as_str());
    }
    clear_params_const_strings(&func.params, &mut fn_consts);
    for s in &body.statements {
        collect_from_statement(s, source, register_object, in_scope, &mut fn_consts, results);
    }
}

fn clear_params_const_strings(
    params: &oxc_ast::ast::FormalParameters,
    const_strings: &mut HashMap<String, String>,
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
    const_strings: &mut HashMap<String, String>,
) {
    for name in crate::ts_resources::bindings::binding_names(pattern) {
        const_strings.remove(&name);
    }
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
