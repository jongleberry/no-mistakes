//! Which files libraries and binaries build without tests, and which files
//! integration tests build. Benches and examples are not recorded.
use super::super::manifests::workspace_deps::{RustManifestTarget, RustPackageMeta};
use super::super::modules::Modules;
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::{fx_set, FxHashMap, PathSet};
use std::path::{Path, PathBuf};

mod product_reads;

#[derive(Default)]
pub(in super::super) struct Compiled {
    /// A resource may belong to a different package from every script reading it.
    build_inputs: FxHashMap<PathBuf, PathSet>,
    fixture_suffixes: FxHashMap<PathBuf, PathSet>,
    /// Package directory, reader file, and literal resource references.
    build_readers: Vec<(PathBuf, PathBuf, Vec<String>)>,
    incomplete: PathSet,
    /// Files a library or binary builds without `cfg(test)`.
    pub(in super::super) product: PathSet,
    /// Files a product library or binary statically reads or embeds.
    pub(in super::super) product_reads: PathSet,
    /// Repository fixture suffixes a product library or binary statically reads.
    product_read_suffixes: PathSet,
    /// File to the entries of the integration tests that build it.
    pub(in super::super) tests: FxHashMap<PathBuf, PathSet>,
}

impl super::super::RustTestFacts {
    pub fn build_input(&self, dir: &Path, path: &Path) -> bool {
        self.compiled.incomplete.contains(dir)
            || self.build_consumers(path).any(|reader| reader == dir)
    }

    // A read_dir input covers descendants as well as the directory itself.
    pub(in super::super) fn build_consumers<'a>(
        &'a self,
        path: &'a Path,
    ) -> impl Iterator<Item = &'a PathBuf> {
        let readers = super::fixture_suffixes::path_fixture_suffixes(path)
            .filter_map(|suffix| self.compiled.fixture_suffixes.get(suffix));
        path.ancestors()
            .filter_map(|input| self.compiled.build_inputs.get(input))
            .chain(readers)
            .flatten()
    }
}

impl Compiled {
    pub(super) fn record_build(
        &mut self,
        dir: &Path,
        meta: &RustPackageMeta,
        build: Option<super::super::owners::build::BuildFiles>,
    ) {
        // An excluded script can mount visible modules. Check only its existence,
        // leaving the tree incomplete unless the default script is known absent.
        let Some(script) = meta.build_script.as_ref() else {
            return;
        };
        let Some(build) = build else {
            if meta.explicit_build || !matches!(script.try_exists(), Ok(false)) {
                self.incomplete.insert(dir.to_owned());
            }
            return;
        };
        if build.incomplete {
            self.incomplete.insert(dir.to_owned());
        }
        for (file, refs) in build.readers {
            self.build_readers.push((dir.to_owned(), file, refs));
        }
        for input in build.files.into_iter().chain(build.rerun_inputs) {
            self.build_inputs
                .entry(input)
                .or_default()
                .insert(dir.to_owned());
        }
    }

    pub(super) fn has_build_readers(&self) -> bool {
        !self.build_readers.is_empty()
    }

    pub(in super::super) fn incomplete_builds(&self) -> impl Iterator<Item = &PathBuf> {
        self.incomplete.iter()
    }

    pub(in super::super) fn product_reads_contains(&self, path: &Path) -> bool {
        path.ancestors()
            .any(|read| self.product_reads.contains(read))
            || super::fixture_suffixes::path_fixture_suffixes(path)
                .any(|suffix| self.product_read_suffixes.contains(suffix))
    }

    /// Share the resource graph's resolved targets and retain unresolved
    /// references so deleting a cross-package resource still selects readers.
    pub(super) fn record_build_resources<'a, I: Iterator<Item = &'a Path>>(
        &mut self,
        resolve: impl Fn(&Path, &Path, &str) -> I,
    ) {
        for (dir, file, refs) in std::mem::take(&mut self.build_readers) {
            for spec in &refs {
                let spec = spec.strip_prefix("computed:").unwrap_or(spec.as_str());
                self.record_reference(&dir, &file, spec);
                for target in resolve(&file, &dir, spec) {
                    self.build_inputs
                        .entry(target.to_owned())
                        .or_default()
                        .insert(dir.clone());
                }
            }
        }
    }

    // Keep unresolved references too. A deletion has no current resource edge.
    fn record_reference(&mut self, dir: &Path, file: &Path, spec: &str) {
        let entry = if let Some(suffix) = spec.strip_prefix("repo:") {
            self.fixture_suffixes
                .entry(suffix.trim_end_matches('/').into())
        } else if let Some(path) = fixture_path(file, dir, spec) {
            self.build_inputs.entry(path)
        } else {
            return;
        };
        entry.or_default().insert(dir.to_owned());
    }

    /// A library or binary builds its files even when Cargo does not test it,
    /// so every declared target counts, disabled tests included. `seeds` adds
    /// the inferred ones. What only tests compile is not a product file.
    pub(super) fn record(
        &mut self,
        targets: &[RustManifestTarget],
        seeds: &[(&Path, &'static str, String)],
        modules: &Modules<'_>,
    ) {
        // `seeds` already holds the enabled declared targets.
        let disabled = targets.iter().filter(|target| !target.enabled);
        let disabled = disabled.map(|t| (t.entry.as_path(), t.flag));
        for (entry, flag) in disabled.chain(seeds.iter().map(|(entry, flag, _)| (*entry, *flag))) {
            match flag {
                "--lib" | "--bin" => self.product.extend(built(entry, modules, false)),
                "--test" => {
                    for file in built(entry, modules, true) {
                        let entries = self.tests.entry(file).or_default();
                        entries.insert(entry.to_path_buf());
                    }
                }
                _ => {}
            }
        }
    }
}

/// The files `entry` compiles, with or without what only `cfg(test)` adds.
pub(super) fn built(entry: &Path, modules: &Modules<'_>, with_tests: bool) -> PathSet {
    let mut files = fx_set();
    let mut queue = vec![entry];
    while let Some(file) = queue.pop() {
        let parsed = modules.inventory.get(file).map(|(_, parsed)| *parsed);
        if (!with_tests && parsed.is_some_and(|p| p.test_only)) || !files.insert(file.to_path_buf())
        {
            continue;
        }
        let children = modules.child_file_links(file).iter();
        queue.extend(
            children
                .filter(|(_, _, _, test_only, _)| with_tests || !test_only)
                .map(|link| link.2),
        );
        let includes = modules.includes_for_file(file).iter();
        queue.extend(
            includes
                .filter(|(_, _, test_only, _)| with_tests || !test_only)
                .map(|link| link.1),
        );
    }
    files
}

pub(in super::super) fn fixture_path(file: &Path, owner: &Path, spec: &str) -> Option<PathBuf> {
    let (base, rel) = spec.split_once(':')?;
    let base = match base {
        "manifest" => owner,
        "file" => file.parent()?,
        _ => return None,
    };
    Some(normalize_path(&base.join(rel)))
}
