fn compile_globs(globs: &[String]) -> Option<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    let mut any = false;
    for glob in globs {
        if let Ok(compiled) = Glob::new(glob) {
            builder.add(compiled);
            any = true;
        }
    }
    any.then(|| builder.build().ok()).flatten()
}

/// An unread client in another language can hide the edge to this route.
pub(super) fn reaches_route(args: &PlanArgs, prepared: &PreparedTestPlanRequest) -> bool {
    let graph = prepared.graph().expect("initialized plan graph");
    let roots = changed_roots(args, prepared);
    let nodes: Vec<_> = roots.iter().map(NodeId::file).collect();
    let mut paths = roots;
    for entry in graph.dependents_of(&nodes, None, None) {
        if let NodeId::File(path) = entry.node {
            paths.insert(path.to_path_buf());
        }
    }
    paths.iter().any(|path| graph.is_backend_route_file(path))
        || prepared
            .prepared_graph_config()
            .any_ts_route_file(&prepared.root, paths.iter().map(PathBuf::as_path))
}

fn matches_rel(root: &Path, path: &Path, set: &GlobSet) -> bool {
    set.is_match(path.strip_prefix(root).unwrap_or(path))
}

fn is_framework_file(framework: TestFramework, path: &Path) -> bool {
    let ext = path.extension().and_then(|ext| ext.to_str());
    match framework {
        TestFramework::Swift => ext == Some("swift"),
        TestFramework::Dotnet => ext == Some("cs"),
        _ => matches!(
            ext,
            Some("ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs")
        ),
    }
}

fn path_source_language(path: &Path) -> Option<SourceLanguage> {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("py") => Some(SourceLanguage::Python),
        Some("go") => Some(SourceLanguage::Go),
        Some("rs") => Some(SourceLanguage::Rust),
        Some("rb") => Some(SourceLanguage::Ruby),
        Some("php") => Some(SourceLanguage::Php),
        Some("java") => Some(SourceLanguage::Java),
        Some("kt" | "kts") => Some(SourceLanguage::Kotlin),
        Some("ex" | "exs") => Some(SourceLanguage::Elixir),
        Some("dart") => Some(SourceLanguage::Dart),
        _ => match path.file_name().and_then(|name| name.to_str()) {
            Some("go.mod") => Some(SourceLanguage::Go),
            Some("Cargo.toml") => Some(SourceLanguage::Rust),
            Some("composer.json") => Some(SourceLanguage::Php),
            Some("pubspec.yaml") => Some(SourceLanguage::Dart),
            _ => None,
        },
    }
}
