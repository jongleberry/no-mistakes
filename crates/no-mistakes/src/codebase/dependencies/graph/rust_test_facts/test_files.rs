//! Which files are tests themselves, and which run as a binary.
use super::{modules::Modules, RustTestFacts};
use std::path::{Path, PathBuf};

mod failed_readers;

#[doc(hidden)]
pub struct InlineTest {
    pub name: String,
    pub line: usize,
    pub uses_parent: bool,
}

impl RustTestFacts {
    /// Missing files have no compiled targets. Use the manifest's explicit
    /// test paths and the same discovery rules as for files still on disk.
    #[doc(hidden)]
    pub fn integration_entry(&self, path: &Path, owner: &Path) -> bool {
        self.explicit_test(path)
            || self
                .crates
                .get(owner)
                .and_then(|pkg| pkg.inferred_directory(path, owner))
                == Some("tests")
    }

    #[doc(hidden)]
    pub fn explicit_test(&self, path: &Path) -> bool {
        self.explicit_tests.contains(path)
    }
    #[doc(hidden)]
    pub fn test_only_module(&self, path: &Path) -> bool {
        self.test_only_modules.contains(path)
    }
    #[doc(hidden)]
    pub fn explicit_test_helper(&self, path: &Path) -> bool {
        self.test_helpers.contains(path)
    }
    #[doc(hidden)]
    pub fn inline(&self, path: &Path) -> &[InlineTest] {
        self.inline.get(path).map_or(&[], Vec::as_slice)
    }
    #[doc(hidden)]
    pub fn include_parents(&self, path: &Path) -> &[PathBuf] {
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
        !self.compiled.product.contains(path)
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

    pub(super) fn record_stand_ins(&mut self, modules: &Modules<'_>) {
        // The modules of an integration test are no product to replace. A file
        // that it only mounts as well still is, in the unit tests.
        let files = modules.stand_ins().filter(|file| {
            let targets = self.test_module_targets.get(*file);
            !self.compiled.product.contains(*file)
                && targets.is_none_or(|all| {
                    all.is_empty()
                        || all
                            .iter()
                            .any(|t| matches!(t.target_flag, "--lib" | "--bin"))
                })
        });
        self.stand_ins.extend(files.map(Path::to_path_buf));
    }

    /// Whether only tests build `path`, in place of a module of the product.
    pub fn stands_in(&self, path: &Path) -> bool {
        self.stand_ins.contains(path)
    }

    /// Whether the filter of the test module `path` matches no test.
    pub fn runs_no_test(&self, path: &Path) -> bool {
        self.test_module_targets.get(path).is_some_and(|targets| {
            !targets.is_empty()
                && targets
                    .iter()
                    .all(|target| target.module_path.is_some() && !target.holds_tests)
        })
    }

    /// Whether selecting `path` leaves open which tests a change needs.
    pub fn proves_nothing(&self, path: &Path) -> bool {
        self.stands_in(path) || self.runs_no_test(path)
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

    /// Whether the integration test `test` compiles its own copy of `file`, a
    /// file that a library or binary also builds, as `#[path]` does. It then
    /// tests that copy, not the code other files use.
    pub fn mounts(&self, test: &Path, file: &Path) -> bool {
        let tests = &self.compiled.tests;
        test != file
            && self.compiled.product.contains(file)
            && tests.get(test).is_some_and(|of_test| {
                tests
                    .get(file)
                    .is_some_and(|of_file| of_test.iter().any(|entry| of_file.contains(entry)))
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

    pub(super) fn record_inline_tests<'a>(
        &mut self,
        file: &'a Path,
        inline: &[super::syntax::Inline],
        resolver: &super::resolution::Resolver<'a, '_>,
    ) {
        self.inline.insert(
            file.to_path_buf(),
            inline
                .iter()
                .map(|test| InlineTest {
                    name: test.name.clone(),
                    line: test.line,
                    uses_parent: test.paths.iter().any(|path| {
                        resolver
                            .resolve(path, file)
                            .is_some_and(|t| t.file == file && t.inline == test.parent)
                    }),
                })
                .collect(),
        );
    }

    pub fn integration_test_of(&self, path: &Path, package: &Path) -> bool {
        self.test_module_targets.get(path).is_some_and(|targets| {
            targets
                .iter()
                .any(|t| t.target_flag == "--test" && t.package_dir == package)
        })
    }

    pub fn integration_entries(&self, file: &Path) -> impl Iterator<Item = &PathBuf> {
        self.compiled.tests.get(file).into_iter().flatten()
    }

    pub fn has_integration_tests(&self, package: &Path) -> bool {
        self.test_module_targets
            .keys()
            .any(|path| self.integration_test_of(path, package))
    }
}
