use super::super::default_compile_files;
use super::{attribute, compile_patterns, BTreeSet, Items, Node, Path, PathBuf};
impl Items<'_> {
    pub(super) fn compile(&mut self, item: Node<'_, '_>, uncertain: bool) {
        let directory = self.directory;
        let inventory = self.inventory;
        // XML decoding must precede MSBuild list splitting. For example,
        // the semicolon in R&amp;D belongs to a single path component.
        let paths = |name| {
            attribute(item, name)
                .into_iter()
                .flat_map(|list| list.split(';'))
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .flat_map(|value| compile_patterns::expand(directory, value, inventory))
        };
        // Exclusions affect only this Include, never earlier additions.
        let excluded: BTreeSet<_> = paths("Exclude").collect();
        if let Some(value) = attribute(item, "Include") {
            let mut candidates = Vec::new();
            for part in value
                .split(';')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .filter(|part| ["$(", "@(", "%("].iter().any(|token| part.contains(token)))
            {
                self.metadata.unresolved_includes.insert(part.to_string());
                candidates.extend(dynamic_candidates(directory, part, inventory));
            }
            self.possible(
                candidates
                    .into_iter()
                    .filter(|file| !excluded.contains(file)),
            );
        }
        let added = paths("Include").filter(|file| !excluded.contains(file));
        if uncertain {
            self.possible(added);
            for path in paths("Remove") {
                if self.files.contains(&path) {
                    if !self.metadata.speculative.contains(&path) {
                        self.metadata.uncertain_removed.insert(path.clone());
                    }
                    self.metadata.speculative.insert(path);
                }
            }
        } else {
            for path in added {
                self.metadata.speculative.remove(&path);
                self.metadata.uncertain_removed.remove(&path);
                self.files.insert(path);
            }
            for path in paths("Remove") {
                self.metadata.speculative.remove(&path);
                self.metadata.uncertain_removed.remove(&path);
                self.files.remove(&path);
            }
        }
    }

    pub(super) fn possible(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        for path in paths {
            if self.files.insert(path.clone()) {
                self.metadata.speculative.insert(path);
            }
        }
    }
}

// Keep the static portion of an otherwise unresolved include. A wildcard
// before the expression widens the search to its last static directory because
// the property needed for exact wildcard expansion is unknown.
fn dynamic_candidates(directory: &Path, value: &str, inventory: &[PathBuf]) -> Vec<PathBuf> {
    let cut = ["$(", "@(", "%("]
        .iter()
        .filter_map(|token| value.find(token))
        .min()
        .unwrap_or(0);
    if let Some(wildcard) = value.find(['*', '?']).filter(|index| *index < cut) {
        let before = &value[..wildcard];
        let root = before
            .rfind(['/', '\\'])
            .map(|index| &before[..=index])
            .unwrap_or("");
        if root.is_empty() {
            return default_compile_files(inventory, directory)
                .into_iter()
                .collect();
        }
        let base = crate::codebase::dotnet::resolve_msbuild_path(directory, root);
        return inventory
            .iter()
            .filter(|file| file.extension().and_then(|ext| ext.to_str()) == Some("cs"))
            .filter(|file| file.starts_with(&base))
            .cloned()
            .collect();
    }
    let prefix = &value[..cut];
    if prefix.is_empty() {
        return default_compile_files(inventory, directory)
            .into_iter()
            .collect();
    }
    let base = crate::codebase::dotnet::resolve_msbuild_path(directory, prefix);
    let needle = no_mistakes_invocation::RepoPath::slash_os_display(&base);
    inventory
        .iter()
        .filter(|file| file.extension().and_then(|ext| ext.to_str()) == Some("cs"))
        .filter(|file| {
            no_mistakes_invocation::RepoPath::slash_os_display(file).starts_with(&needle)
        })
        .cloned()
        .collect()
}
