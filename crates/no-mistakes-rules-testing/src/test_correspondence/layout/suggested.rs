use super::{Language, Layout};
use std::path::{Path, PathBuf};

impl Layout<'_> {
    /// A test path that this layout accepts for `source`: beside it when that is allowed,
    /// otherwise in a test directory. Java and Kotlin build tests from a source set of
    /// their own, so for a source in a source directory the test directory comes first.
    pub fn suggested_test(&self, source: &Path, package: &Path) -> Option<PathBuf> {
        let stem = source.file_stem()?.to_str()?;
        let extension = source.extension()?.to_str()?;
        let directory = source.parent()?;
        let relative = directory.strip_prefix(package).ok()?;
        let beside = vec![directory.to_path_buf()];
        let mirrored: Vec<_> = self
            .source_directories
            .iter()
            .filter_map(|dir| Some((*dir, relative.strip_prefix(dir).ok()?)))
            .flat_map(|(dir, rest)| {
                self.test_directories_of(dir)
                    .map(move |tests| package.join(tests).join(rest))
            })
            .collect();
        let (first, second) = match self.options.language {
            Language::Java | Language::Kotlin => (mirrored, beside),
            _ => (beside, mirrored),
        };
        let whole = self
            .directories
            .iter()
            .map(|dir| package.join(dir).join(relative));
        let suffix = format!(".{extension}");
        let names: Vec<_> = self
            .patterns
            .iter()
            .filter(|pattern| pattern.ends_with(&suffix))
            .map(|pattern| pattern.replacen('*', stem, 1))
            .collect();
        first
            .into_iter()
            .chain(second)
            .chain(whole)
            .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
            .find(|test| {
                self.test_location(test, package, false, false, None)
                    .is_some_and(|location| {
                        !location.integration && location.expected.iter().any(|path| path == source)
                    })
            })
    }

    /// The test directories, first the one named after the source directory:
    /// `src/jvmTest/kotlin` for `src/jvmMain/kotlin`.
    fn test_directories_of(&self, source: &str) -> impl Iterator<Item = &str> {
        let twin = source.replace("main", "test").replace("Main", "Test");
        let (own, others): (Vec<&str>, Vec<&str>) = self
            .directories
            .iter()
            .copied()
            .partition(|dir| *dir == twin);
        own.into_iter().chain(others)
    }
}
