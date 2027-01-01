use std::path::PathBuf;

pub(super) fn fixture(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/lang-frontends")
            .join(name),
    )
}

pub(super) fn store_for(files: &[PathBuf]) -> crate::codebase::ts_source::SourceStore {
    crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(files),
    ))
}

pub(super) fn all_files(root: &std::path::Path) -> Vec<PathBuf> {
    crate::codebase::ts_source::discover_visible_paths(root)
        .into_iter()
        .map(|path| root.join(path))
        .collect()
}

pub(super) fn php_symbols_from_source(source: &str) -> Option<super::facts::SubjectSymbols> {
    super::correspondence_symbols::parsed(tree_sitter_php::LANGUAGE_PHP.into(), source, |root| {
        Some(super::correspondence_symbols::php_symbols(root, source))
    })
}
