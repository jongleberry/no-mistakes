use no_mistakes_core::codebase::package_deps;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, JsonLoadError, SourceStore};
use no_mistakes_rules_quality::package_json_nested_workspace_coverage::{
    Manifest, UnparsedManifest, WorkspaceInputs,
};
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub(super) fn collect(
    root: &Path,
    files: &[PathBuf],
    sources: &SourceStore,
) -> (Vec<Manifest>, Vec<UnparsedManifest>) {
    let mut manifests = Vec::new();
    let mut unparsed = Vec::new();
    for path in files
        .iter()
        .filter(|path| path.file_name().and_then(|name| name.to_str()) == Some("package.json"))
    {
        match sources.parse_json_path(path) {
            Ok(value) => manifests.push(Manifest {
                path: path.clone(),
                dir: path.parent().unwrap_or(root).to_path_buf(),
                name: value
                    .get("name")
                    .and_then(|value| value.as_str())
                    .map(str::to_string),
            }),
            // Git can still list a file that is gone from disk.
            Err(JsonLoadError::Io(error)) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => unparsed.push(UnparsedManifest {
                path: path.clone(),
                line: match &error {
                    JsonLoadError::Syntax(error) => error.line().max(1),
                    JsonLoadError::Io(_) => 1,
                },
                error: error.to_string(),
            }),
        }
    }
    manifests.sort_by_key(|manifest| relative_slash_path(root, &manifest.path));
    (manifests, unparsed)
}

pub(super) struct StoreInputs<'a>(pub(super) &'a SourceStore);

impl WorkspaceInputs for StoreInputs<'_> {
    fn entries(&self, path: &Path) -> Vec<String> {
        super::workspace::entries(path, self.0)
    }
    fn line(&self, path: &Path) -> usize {
        super::workspace::line(path, self.0)
    }
    fn entry_line(&self, path: &Path, entry: &str) -> usize {
        super::workspace::entry_line(path, entry, self.0)
    }
    fn matching_dependencies(
        &self,
        manifest: &Manifest,
        prefixes: &[String],
        fields: &[&str],
    ) -> BTreeSet<String> {
        package_deps::dependency_entries_from_source_store(&manifest.path, fields, self.0)
            .into_iter()
            .filter(|dep| prefixes.iter().any(|prefix| dep.name.starts_with(prefix)))
            .map(|dep| dep.name)
            .collect()
    }
}
