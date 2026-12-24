//! Which files are tests themselves, and which run as a binary.
use super::{InlineTest, RustTestFacts};
use std::path::{Path, PathBuf};

impl RustTestFacts {
    pub(crate) fn inline(&self, path: &Path) -> &[InlineTest] {
        self.inline.get(path).map_or(&[], Vec::as_slice)
    }
    pub(crate) fn include_parents(&self, path: &Path) -> &[PathBuf] {
        self.include_parents.get(path).map_or(&[], Vec::as_slice)
    }

    /// Whether `path` is a test itself, so selecting it covers its own change.
    /// A source file with inline tests is not.
    pub fn is_test_file(&self, path: &Path) -> bool {
        if self.test_only_module(path) {
            return true;
        }
        let targets = self.test_module_targets.get(path);
        let targets = targets.map_or(&[][..], Vec::as_slice);
        // A file that a library or binary also builds is source, however a
        // test mounts it.
        let product = |flag| matches!(flag, "--lib" | "--bin");
        !targets.iter().any(|t| product(t.target_flag))
            && (self.explicit_test(path)
                || targets
                    .iter()
                    .any(|t| matches!(t.target_flag, "--test" | "--bench" | "--example")))
    }

    /// Whether `path` is source code that also carries tests. Selecting those
    /// tests says nothing about the tests of the code that uses the file.
    pub fn source_with_tests(&self, path: &Path) -> bool {
        self.files_with_tests.contains(path) && !self.is_test_file(path)
    }

    /// Whether `path` is source code, rather than a test or only tests.
    pub fn is_source_file(&self, path: &Path) -> bool {
        path.extension().is_some_and(|ext| ext == "rs")
            && !self.is_test_file(path)
            && !self.test_only_files.contains(path)
    }

    /// Whether `importer` is linked to `used` only because a glob or
    /// conditional import there may supply what it names.
    pub fn added_link(&self, used: &Path, importer: &Path) -> bool {
        self.added_links
            .get(used)
            .is_some_and(|importers| importers.contains(importer))
    }

    /// Whether `path` is built only into the unit tests of `package`.
    pub fn unit_test_of(&self, path: &Path, package: &Path) -> bool {
        self.test_module_targets.get(path).is_some_and(|targets| {
            !targets.is_empty()
                && targets
                    .iter()
                    .all(|t| matches!(t.target_flag, "--lib" | "--bin") && t.package_dir == package)
        })
    }

    /// Whether the integration test `test` compiles its own copy of `file`,
    /// as `#[path]` does. It then tests that copy, not the code other files use.
    pub fn mounts(&self, test: &Path, file: &Path) -> bool {
        let of = |path| self.test_module_targets.get(path).into_iter().flatten();
        test != file
            && of(test).any(|a| {
                a.target_flag == "--test"
                    && of(file).any(|b| {
                        b.target_flag == a.target_flag
                            && b.target_name == a.target_name
                            && b.package_dir == a.package_dir
                    })
            })
    }

    /// The package whose binary starts at `path`.
    pub fn binary_entry_package(&self, path: &Path) -> Option<&Path> {
        self.workspace_deps
            .packages
            .iter()
            .find(|(_, meta)| {
                meta.targets
                    .iter()
                    .any(|t| t.enabled && t.flag == "--bin" && t.entry == path)
            })
            .map(|(dir, _)| dir.as_path())
    }

    pub fn integration_test_of(&self, path: &Path, package: &Path) -> bool {
        self.test_module_targets.get(path).is_some_and(|targets| {
            targets
                .iter()
                .any(|t| t.target_flag == "--test" && t.package_dir == package)
        })
    }

    pub fn has_integration_tests(&self, package: &Path) -> bool {
        self.test_module_targets
            .keys()
            .any(|path| self.integration_test_of(path, package))
    }
}
