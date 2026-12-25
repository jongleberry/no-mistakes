use super::Layout;
use std::path::{Path, PathBuf};

impl Layout<'_> {
    /// A test path that this layout accepts for `source`: beside it when that is allowed,
    /// otherwise in a test directory.
    pub fn suggested_test(&self, source: &Path, package: &Path) -> Option<PathBuf> {
        let stem = source.file_stem()?.to_str()?;
        let extension = source.extension()?.to_str()?;
        let directory = source.parent()?;
        let relative = directory.strip_prefix(package).ok()?;
        let in_sources = self
            .source_directories
            .iter()
            .filter_map(|dir| relative.strip_prefix(dir).ok());
        let mirrored = in_sources.chain([relative]).flat_map(|rest| {
            self.directories
                .iter()
                .map(move |dir| package.join(dir).join(rest))
        });
        let suffix = format!(".{extension}");
        let names: Vec<_> = self
            .patterns
            .iter()
            .filter(|pattern| pattern.ends_with(&suffix))
            .map(|pattern| pattern.replacen('*', stem, 1))
            .collect();
        std::iter::once(directory.to_path_buf())
            .chain(mirrored)
            .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
            .find(|test| {
                self.test_location(test, package, false, false, None)
                    .is_some_and(|location| {
                        !location.integration && location.expected.iter().any(|path| path == source)
                    })
            })
    }
}
