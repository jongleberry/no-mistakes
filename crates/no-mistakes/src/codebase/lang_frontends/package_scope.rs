//! A language that was never enabled cannot prove the absence of edges.
use crate::config::v2::NoMistakesConfig;
use std::path::Path;

#[doc(hidden)]
pub fn gap(
    root: &Path,
    config: &NoMistakesConfig,
    file: &Path,
    sources: &crate::codebase::ts_source::SourceStore,
    cargo: Option<&crate::codebase::dependencies::graph::rust_test_facts::RustTestFacts>,
    rust: Option<&super::LangFactMap>,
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
    let covered = if setting == "rust.packages" {
        let excluded = cargo.map_or_else(
            || rust.map_or(&[][..], |facts| facts.rust_exclusions.as_slice()),
            |facts| facts.excluded_dirs.as_slice(),
        );
        let configured = |path: &Path| {
            roots.iter().any(|dir| path.starts_with(dir))
                && !excluded.iter().any(|dir| path.starts_with(dir))
        };
        if let Some(owners) = cargo.and_then(|facts| facts.owners_of(file)) {
            owners.iter().any(|owner| configured(owner))
        } else {
            configured(cargo.and_then(|facts| facts.owner(file)).unwrap_or(file))
                || rust
                    .and_then(|facts| facts.compiled_by.get(file))
                    .is_some_and(|owners| owners.values().any(|owner| configured(owner)))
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
