use super::super::default_compile_files;
use super::{attribute, compile_patterns, BTreeSet, Items, Node, PathBuf};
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
        if attribute(item, "Include")
            .is_some_and(|value| ["$(", "@(", "%("].iter().any(|token| value.contains(token)))
        {
            self.possible(
                default_compile_files(inventory, directory)
                    .into_iter()
                    .filter(|file| !excluded.contains(file)),
            );
        }
        let added = paths("Include").filter(|file| !excluded.contains(file));
        if uncertain {
            self.possible(added);
        } else {
            for path in added {
                self.metadata.speculative.remove(&path);
                self.files.insert(path);
            }
            for path in paths("Remove") {
                self.metadata.speculative.remove(&path);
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
