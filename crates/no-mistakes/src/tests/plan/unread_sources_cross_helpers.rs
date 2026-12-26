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
