use super::super::manifests::Package;
use super::super::uncertainty::{self, ScanContext};
use super::Modules;
use crate::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use crate::fx::FxHashMap;
use std::path::{Path, PathBuf};

pub(super) fn record_file_flags(
    facts: &mut RustTestFacts,
    packages: &FxHashMap<PathBuf, Package>,
    modules: &Modules<'_>,
    (root, files): (&Path, &[PathBuf]),
) {
    let context = ScanContext {
        root,
        files: files.iter().cloned().collect(),
        nested: uncertainty::nested_packages(packages),
    };
    for (&file, &(owner, parsed)) in &modules.inventory {
        uncertainty::record_owned_scan(
            facts,
            &context,
            (file, owner),
            parsed,
            modules.unresolved_includes.get(file).copied(),
        );
    }
}
