//! A language that was never enabled cannot prove the absence of edges.
use crate::config::v2::NoMistakesConfig;
use std::path::Path;

pub(crate) fn gap(
    root: &Path,
    config: &NoMistakesConfig,
    file: &Path,
    sources: &crate::codebase::ts_source::SourceStore,
    cargo: Option<&crate::codebase::dependencies::graph::rust_test_facts::RustTestFacts>,
    excluded: &[std::path::PathBuf],
) -> Option<String> {
    let tests = &config.tests;
    let (setting, entries) = match file.extension()?.to_str()? {
        "py" => ("python.packages", &tests.python.packages),
        "go" => ("go.modules", &tests.go.modules),
        "rb" => ("rails.apps", &tests.rails.apps),
        "php" => ("php.apps", &tests.php.apps),
        "rs" => ("rust.packages", &tests.rust.packages),
        "java" => ("java.packages", &tests.java.packages),
        "kt" => ("kotlin.packages", &tests.kotlin.packages),
        "ex" | "exs" => ("elixir.apps", &tests.elixir.apps),
        "dart" => ("dart.packages", &tests.dart.packages),
        _ => return None,
    };
    let roots = super::configured_roots(root, entries);
    let covered = if setting == "rust.packages" && excluded.iter().any(|dir| file.starts_with(dir))
    {
        false
    } else if let Some(cargo) = cargo {
        // Explicit Cargo discovery can select standalone crates too. A root
        // manifest alone says nothing about an unowned source file.
        if roots.is_empty() {
            sources
                .inventory()
                .id_for_path(&no_mistakes_invocation::RepoPath::resolve_os_path(
                    root,
                    "Cargo.toml",
                ))
                .is_some()
                && (cargo.owner(file).is_some()
                    || cargo
                        .owners_of(file)
                        .is_some_and(|owners| !owners.is_empty()))
        } else if cargo.excluded_dirs.iter().any(|dir| file.starts_with(dir)) {
            false
        } else if let Some(owners) = cargo.owners_of(file) {
            owners
                .iter()
                .any(|owner| roots.iter().any(|dir| owner.starts_with(dir)))
        } else if let Some(owner) = cargo.owner(file) {
            roots.iter().any(|dir| owner.starts_with(dir))
        } else {
            roots.iter().any(|dir| file.starts_with(dir))
        }
    } else if setting == "go.modules" {
        super::go::in_module(file, &roots, |dir| {
            sources
                .inventory()
                .id_for_path(&dir.join("go.mod"))
                .is_some()
        })
    } else {
        roots.iter().any(|dir| file.starts_with(dir))
    };
    if covered {
        return None;
    }
    Some(format!("Language dependencies are incomplete for this file. Add its containing project to tests.{setting}"))
}
