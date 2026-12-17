use super::super::default_compile_files;
use super::{attribute, compile_patterns, BTreeSet, Items, Node, Path, PathBuf};
use no_mistakes_invocation::platform::path::is_windows_host;
use no_mistakes_invocation::RepoPath;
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
            self.possible_widened(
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
                self.metadata.widened.remove(&path);
                self.metadata.uncertain_removed.remove(&path);
                self.files.insert(path);
            }
            for path in paths("Remove") {
                self.metadata.speculative.remove(&path);
                self.metadata.widened.remove(&path);
                self.metadata.uncertain_removed.remove(&path);
                self.files.remove(&path);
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
        let rooted = inventory
            .iter()
            .filter(|file| file.extension().and_then(|ext| ext.to_str()) == Some("cs"))
            .filter(|file| candidate_path_starts_with(file, &base))
            .cloned();
        return with_possible_list_tail(directory, inventory, rooted);
    }
    let prefix = &value[..cut];
    if prefix.is_empty() {
        return default_compile_files(inventory, directory)
            .into_iter()
            .collect();
    }
    let base = crate::codebase::dotnet::resolve_msbuild_path(directory, prefix);
    let rooted = inventory
        .iter()
        .filter(|file| file.extension().and_then(|ext| ext.to_str()) == Some("cs"))
        .filter(|file| candidate_path_starts_with(file, &base))
        .cloned();
    with_possible_list_tail(directory, inventory, rooted)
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

fn candidate_path_starts_with(file: &Path, base: &Path) -> bool {
    slash_path_starts_with(file, base, is_windows_host())
}

fn slash_path_starts_with(file: &Path, base: &Path, ignore_case: bool) -> bool {
    let file = RepoPath::slash_os_display(file);
    let base = RepoPath::slash_os_display(base);
    if ignore_case {
        file.to_lowercase().starts_with(&base.to_lowercase())
    } else {
        file.starts_with(&base)
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests {
    use super::*;

    #[test]
    fn candidate_prefix_case_matching_preserves_inventory_spelling() {
        let base = Path::new("/repo/project/Specs");
        let file = Path::new("/repo/project/specs/UnitTests.cs");
        assert!(!slash_path_starts_with(file, base, false));
        assert!(slash_path_starts_with(file, base, true));
    }
}
