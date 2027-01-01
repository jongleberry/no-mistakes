use super::{has_disable_file_comment, FileFacts, NoMistakesConfig, RULE_ID};
use no_mistakes_core::codebase::lang_frontends::configured_roots;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::SourceStore;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod csharp;
mod receiver;
use receiver::{Declarations, Receiver};
mod rust;
mod swift;
#[cfg(test)]
mod tests;

pub(crate) fn is_native_boundary_ext(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("rs" | "cs" | "swift")
    )
}

pub fn configured_native_paths(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: Option<&SourceStore>,
) -> BTreeSet<PathBuf> {
    configured_scope(root, config, files, sources).0
}

pub(super) fn configured_scope(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: Option<&SourceStore>,
) -> (
    BTreeSet<PathBuf>,
    std::collections::HashMap<PathBuf, no_mistakes_core::codebase::dotnet::ProjectOwner>,
) {
    let mut selected = BTreeSet::new();
    if !config.tests.rust.packages.is_empty() {
        let roots = configured_roots(root, &config.tests.rust.packages);
        selected.extend(files_under_ext(files, &roots, "rs"));
    }
    if !config.tests.swift.packages.is_empty() {
        let roots = configured_roots(root, &config.tests.swift.packages);
        selected.extend(files_under_ext(files, &roots, "swift"));
    }
    let dotnet_projects =
        no_mistakes_core::codebase::dotnet::configured_projects(root, &config.tests.dotnet);
    let owners = no_mistakes_core::codebase::dotnet::configured_source_files(
        root,
        files,
        &dotnet_projects,
        sources,
    );
    selected.extend(owners.keys().cloned());
    (selected, owners)
}

pub fn extract_native(path: &Path, source: &str) -> (FileFacts, Option<String>) {
    let disabled = has_disable_file_comment(source, RULE_ID);
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("rs") => rust::extract(source, disabled),
        Some("cs") => csharp::extract(source, disabled),
        Some("swift") => swift::extract(source, disabled),
        _ => (FileFacts::default(), None),
    }
}

fn files_under_ext(files: &[PathBuf], roots: &[PathBuf], ext: &str) -> Vec<PathBuf> {
    files
        .iter()
        .filter(|path| path.extension().and_then(|value| value.to_str()) == Some(ext))
        .filter(|path| roots.iter().any(|root| path.starts_with(root)))
        .map(|path| normalize_path(path))
        .collect()
}
