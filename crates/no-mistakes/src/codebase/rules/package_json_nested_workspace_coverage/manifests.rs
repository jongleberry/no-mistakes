use crate::codebase::package_deps;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_rules_quality::package_json_nested_workspace_coverage::{
    Manifest, WorkspaceInputs,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) fn collect(root: &Path, files: &[PathBuf], sources: &SourceStore) -> Vec<Manifest> {
    let mut manifests = files
        .iter()
        .filter(|path| path.file_name().and_then(|name| name.to_str()) == Some("package.json"))
        .filter_map(|path| {
            let value = sources.parse_json_path(path).ok()?;
            let name = value
                .get("name")
                .and_then(|value| value.as_str())
                .map(str::to_string);
            Some(Manifest {
                path: path.clone(),
                dir: path.parent()?.to_path_buf(),
                name,
            })
        })
        .collect::<Vec<_>>();
    manifests.sort_by_key(|manifest| relative_slash_path(root, &manifest.path));
    manifests
}

impl WorkspaceInputs for SourceStore {
    fn entries(&self, path: &Path) -> Vec<String> {
        super::workspace::entries(path, self)
    }
    fn line(&self, path: &Path) -> usize {
        super::workspace::line(path, self)
    }
    fn entry_line(&self, path: &Path, entry: &str) -> usize {
        super::workspace::entry_line(path, entry, self)
    }
    fn matching_dependencies(
        &self,
        manifest: &Manifest,
        prefixes: &[String],
        fields: &[&str],
    ) -> BTreeSet<String> {
        package_deps::dependency_entries_from_source_store(&manifest.path, fields, self)
            .into_iter()
            .filter(|dep| prefixes.iter().any(|prefix| dep.name.starts_with(prefix)))
            .map(|dep| dep.name)
            .collect()
    }
}
