use super::super::default_compile_files;
use super::{compile_patterns, BTreeSet, Items, Node, Path, PathBuf};
impl Items<'_> {
    pub(super) fn compile(&mut self, item: Node<'_, '_>, uncertainty: u8) {
        let include = super::properties::attribute_list(item, "Include", &self.properties);
        let exclude = super::properties::attribute_list(item, "Exclude", &self.properties);
        let remove = super::properties::attribute_list(item, "Remove", &self.properties);
        let directory = self.directory;
        let inventory = self.inventory;
        // XML decoding must precede MSBuild list splitting. For example,
        // the semicolon in R&amp;D belongs to a single path component.
        // A known literal property is substituted before that split, because
        // MSBuild expands properties before it splits Include on semicolons.
        let excluded: BTreeSet<_> = split_paths(directory, inventory, exclude.as_deref())
            .into_iter()
            .collect();
        if let Some(value) = include.as_deref() {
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
            self.possible_widened(
                candidates
                    .into_iter()
                    .filter(|file| !excluded.contains(file)),
            );
        }
        let added = split_paths(directory, inventory, include.as_deref())
            .into_iter()
            .filter(|file| !excluded.contains(file));
        if uncertainty == 0 {
            for path in added {
                self.metadata.speculative.remove(&path);
                self.metadata.widened.remove(&path);
                self.metadata.uncertain_removed.remove(&path);
                self.files.insert(path);
            }
        } else {
            self.possible(added);
        }
        for path in split_paths(directory, inventory, remove.as_deref()) {
            if uncertainty == 0 {
                self.metadata.speculative.remove(&path);
                self.metadata.widened.remove(&path);
                self.metadata.uncertain_removed.remove(&path);
                self.files.remove(&path);
            } else if self.files.contains(&path) {
                if !self.metadata.speculative.contains(&path) {
                    self.metadata.uncertain_removed.insert(path.clone());
                }
                self.metadata.speculative.insert(path);
            }
        }
    }

    pub(super) fn possible(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        for path in paths {
            if self.files.insert(path.clone()) {
                self.metadata.speculative.insert(path.clone());
            }
            self.metadata.widened.remove(&path);
        }
    }

    pub(super) fn possible_widened(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        for path in paths {
            if self.files.insert(path.clone()) {
                self.metadata.speculative.insert(path.clone());
                self.metadata.widened.insert(path);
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
        let rooted = rooted_candidates(inventory, &base, super::prefix::ends_with_separator(root));
        return with_possible_list_tail(directory, inventory, rooted);
    }
    let prefix = &value[..cut];
    if prefix.is_empty() {
        return default_compile_files(inventory, directory)
            .into_iter()
            .collect();
    }
    let base = crate::codebase::dotnet::resolve_msbuild_path(directory, prefix);
    let rooted = rooted_candidates(inventory, &base, super::prefix::ends_with_separator(prefix));
    with_possible_list_tail(directory, inventory, rooted)
}

fn split_paths(directory: &Path, inventory: &[PathBuf], list: Option<&str>) -> Vec<PathBuf> {
    list.into_iter()
        .flat_map(|list| list.split(';'))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .flat_map(|value| compile_patterns::expand(directory, value, inventory))
        .collect()
}

fn rooted_candidates(inventory: &[PathBuf], base: &Path, directory_boundary: bool) -> Vec<PathBuf> {
    inventory
        .iter()
        .filter(|file| file.extension().and_then(|ext| ext.to_str()) == Some("cs"))
        .filter(|file| super::prefix::matches(file, base, directory_boundary))
        .cloned()
        .collect()
}

// MSBuild expands an expression before splitting Include at semicolons, so a
// prefixed expression can still produce later project-relative list entries.
fn with_possible_list_tail(
    directory: &Path,
    inventory: &[PathBuf],
    rooted: impl IntoIterator<Item = PathBuf>,
) -> Vec<PathBuf> {
    let mut candidates: BTreeSet<_> = rooted.into_iter().collect();
    candidates.extend(default_compile_files(inventory, directory));
    candidates.into_iter().collect()
}
