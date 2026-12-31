use super::{
    collect_dart_facts, collect_elixir_facts, collect_go_facts, collect_java_facts,
    collect_kotlin_facts, collect_php_facts, collect_python_facts, collect_ruby_facts,
    collect_rust_facts, go, partition, CollectedLangFacts, LangFrontendConfig,
};
use std::path::{Path, PathBuf};

pub(crate) fn collect_all_lang_facts(
    root: &Path,
    all_files: &[PathBuf],
    config: &LangFrontendConfig,
    sources: &crate::codebase::ts_source::SourceStore,
) -> CollectedLangFacts {
    let parts = partition::partition_files_by_extension(all_files);
    // Each collect_*_facts already file-parallelizes. Overlapping language
    // extractors with nested rayon::join raised language_frontends::extract
    // peak memory 260.8 KB → 688.5 KB, past the extra-join ≤10% memory gate.
    CollectedLangFacts {
        python: collect_python_facts(root, &parts.py, &config.python_packages, sources),
        go: match config.go_build.as_ref() {
            Some(build) => {
                go::build::collect(root, &parts.go, &config.go_modules, sources, Some(build))
            }
            None => collect_go_facts(root, &parts.go, &config.go_modules, sources),
        },
        rust: collect_rust_facts(root, &parts.rs, &config.rust_packages, sources),
        ruby: collect_ruby_facts(root, &parts.rb, &config.rails_apps, sources),
        php: collect_php_facts(
            root,
            &parts.php_universe(),
            &config.php_apps,
            config.php_framework.as_deref(),
            sources,
        ),
        java: collect_java_facts(root, &parts.java, &config.java_packages, sources),
        kotlin: collect_kotlin_facts(root, &parts.kt, &config.kotlin_packages, sources),
        elixir: collect_elixir_facts(root, &parts.elixir, &config.elixir_apps, sources),
        dart: collect_dart_facts(root, &parts.dart, &config.dart_packages, sources),
        correspondence: std::sync::OnceLock::new(),
        php_subjects: std::sync::OnceLock::new(),
    }
}
