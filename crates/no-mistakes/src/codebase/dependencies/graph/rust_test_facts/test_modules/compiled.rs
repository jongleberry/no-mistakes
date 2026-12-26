//! Which files libraries and binaries build without tests, and which files
//! integration tests build. Benches and examples are not recorded.
use super::super::manifests::workspace_deps::{RustManifestTarget, RustPackageMeta};
use super::super::modules::Modules;
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::{fx_set, FxHashMap, PathSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(in super::super) struct Compiled {
    scripts: PathSet,
    /// A resource may belong to a different package from every script reading it.
    build_inputs: FxHashMap<PathBuf, PathSet>,
    fixture_suffixes: FxHashMap<PathBuf, PathSet>,
    /// A compiled reader may supply resources to several packages' scripts.
    build_readers: FxHashMap<PathBuf, Vec<PathBuf>>,
    incomplete: PathSet,
    /// Files a library or binary builds without `cfg(test)`.
    pub(in super::super) product: PathSet,
    /// File to the entries of the integration tests that build it.
    pub(in super::super) tests: FxHashMap<PathBuf, PathSet>,
}

impl super::super::RustTestFacts {
    /// A removed module may no longer have a declaration in the current tree.
    pub fn build_input(&self, dir: &Path, path: &Path, deleted: bool) -> bool {
        (deleted && self.compiled.scripts.contains(dir))
            || self.compiled.incomplete.contains(dir)
            || self.build_consumers(path).any(|reader| reader == dir)
    }

    // A read_dir input covers descendants as well as the directory itself.
    pub(in super::super) fn build_consumers<'a>(
        &'a self,
        path: &'a Path,
    ) -> impl Iterator<Item = &'a PathBuf> {
        let suffixes = path.ancestors().filter_map(move |dir| {
            let suffix = path.strip_prefix(dir).ok()?;
            (suffix.starts_with("fixtures") || suffix.starts_with("test-cases")).then_some(suffix)
        });
        let readers = suffixes
            .flat_map(Path::ancestors)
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
        modules: &Modules<'_>,
        failed: &PathSet,
        build: Option<super::super::owners::build::BuildFiles>,
    ) {
        // An excluded script can mount visible modules. Check only its existence,
        // leaving the tree incomplete unless the default script is known absent.
        let Some(script) = meta.build_script.as_ref() else {
            return;
        };
        if !meta.explicit_build
            && !modules.files.contains(script)
            && matches!(script.try_exists(), Ok(false))
        {
            return;
        }
        self.scripts.insert(dir.to_owned());
        let Some(build) = build else {
            self.incomplete.insert(dir.to_owned());
            return;
        };
        if build.incomplete {
            self.incomplete.insert(dir.to_owned());
        }
        let mut files = build.files;
        let mut resources = fx_set();
        for file in &files {
            let source = modules.inventory.get(file.as_path());
            if source.is_none_or(|(_, parsed)| !parsed.fixture_refs.is_empty()) {
                let readers = self.build_readers.entry(file.clone()).or_default();
                readers.push(dir.to_owned());
            }
            let Some((owner, parsed)) = source else {
                // A discovered non-module that passed classify_failed is a literal
                // include fragment. Its fixture edges are emitted with ordinary reads.
                if !modules.files.contains(file) || failed.contains(file) {
                    self.incomplete.insert(dir.to_owned());
                }
                continue;
            };
            if parsed.unjudgeable_include || parsed.unresolved_fixture_read {
                self.incomplete.insert(dir.to_owned());
            }
            for spec in &parsed.fixture_refs {
                let spec = spec.strip_prefix("computed:").unwrap_or(spec);
                // Deleted files are absent from the resource index. Retain the
                // same repository-relative suffix for the change lookup.
                if let Some(suffix) = spec.strip_prefix("repo:") {
                    self.fixture_suffixes
                        .entry(suffix.into())
                        .or_default()
                        .insert(dir.to_owned());
                } else if let Some(path) = fixture_path(file, owner, spec) {
                    resources.insert(path);
                }
            }
        }
        files.extend(resources);
        for input in files {
            self.build_inputs
                .entry(input)
                .or_default()
                .insert(dir.to_owned());
        }
    }

    /// Share the resource graph's resolved targets, including repository-relative
    /// suffix matches and computed fixture references.
    pub(super) fn record_resource(&mut self, reader: &Path, target: &Path) {
        for dir in self.build_readers.get(reader).into_iter().flatten() {
            self.build_inputs
                .entry(target.to_owned())
                .or_default()
                .insert(dir.clone());
        }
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
fn built(entry: &Path, modules: &Modules<'_>, with_tests: bool) -> PathSet {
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
                .filter(|(_, _, _, test_only)| with_tests || !test_only)
                .map(|link| link.2),
        );
        let includes = modules.includes_for_file(file).iter();
        queue.extend(
            includes
                .filter(|(_, _, test_only)| with_tests || !test_only)
                .map(|link| link.1),
        );
    }
    files
}

pub(super) fn fixture_path(file: &Path, owner: &Path, spec: &str) -> Option<PathBuf> {
    let (base, rel) = spec.split_once(':')?;
    let base = match base {
        "manifest" => owner,
        "file" => file.parent()?,
        _ => return None,
    };
    Some(normalize_path(&base.join(rel)))
}
