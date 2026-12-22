use super::super::uncertainty;
use super::Modules;
use crate::codebase::dependencies::graph::rust_test_facts::RustTestFacts;

pub(super) fn record_file_flags(facts: &mut RustTestFacts, modules: &Modules<'_>) {
    for (&file, (_, parsed)) in &modules.inventory {
        uncertainty::record_uncertain_scan(
            facts,
            file,
            parsed,
            modules.unresolved_includes.get(file).copied(),
        );
    }
}
