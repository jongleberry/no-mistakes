use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(in crate::tests::configured_plan) fn record_pkg_trigger(
    pkg_triggers: &mut BTreeMap<PathBuf, (String, Vec<PathBuf>)>,
    pkg: PathBuf,
    reason: String,
    list: Vec<PathBuf>,
) {
    pkg_triggers
        .entry(pkg)
        .and_modify(|(_, existing)| {
            for dep in &list {
                if !existing.contains(dep) {
                    existing.push(dep.clone());
                }
            }
        })
        .or_insert((reason, list));
}

pub(super) fn requires_crate_rebuild(
    f: &RustTestFacts,
    owner: Option<&Path>,
    p: &Path,
    deleted: bool,
) -> bool {
    let d = &f.workspace_deps;
    f.macro_export_files.contains(p)
        || owner.is_some_and(|dir| {
            f.build_input(dir, p, deleted)
                || d.ambiguous_dependencies.contains(dir)
                || d.packages
                    .get(dir)
                    .is_some_and(|m| m.proc_macro || m.build_script.as_deref() == Some(p))
        })
}

pub(super) fn is_unjudgeable_file(f: &RustTestFacts, p: &Path) -> bool {
    f.macro_def_files.contains(p)
        || f.unresolved_fixture_readers.contains(p)
        || f.unjudgeable_include_files.contains(p)
        || f.unjudgeable_test_macro_files.contains(p)
        || f.failed.contains(p)
}
