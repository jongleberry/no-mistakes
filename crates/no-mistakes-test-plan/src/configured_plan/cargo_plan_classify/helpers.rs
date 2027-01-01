use super::CargoTriggerContext;
use no_mistakes_core::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub fn record_pkg_trigger(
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

pub fn classify_metadata(
    ctx: &CargoTriggerContext<'_>,
    path: &Path,
    rel: &str,
    owner: Option<&Path>,
    full_suite_reasons: &mut Vec<String>,
    pkg_triggers: &mut BTreeMap<PathBuf, (String, Vec<PathBuf>)>,
) -> Option<bool> {
    if ctx.nested_workspace(path, owner) {
        return Some(false);
    }
    let name = path.file_name().and_then(|n| n.to_str());
    if name == Some("Cargo.lock")
        || (ctx.view.workspace_config_fallback
            && ctx.facts.workspace_deps.workspace_manifests.contains(path))
        || (name == Some("Cargo.toml") && owner.is_none())
    {
        if ctx.view.workspace_config_fallback {
            full_suite_reasons.push(format!("`{rel}` affects Cargo workspace dependencies"));
        }
        return Some(ctx.view.workspace_config_fallback);
    }
    if name != Some("Cargo.toml") {
        return None;
    }
    let Some(pkg) = owner else { return Some(false) };
    let deps = ctx.facts.workspace_deps.transitive_dependents(pkg);
    record_pkg_trigger(
        pkg_triggers,
        pkg.to_path_buf(),
        format!("`{rel}` manifest changed"),
        deps,
    );
    Some(true)
}

pub fn requires_crate_rebuild(f: &RustTestFacts, owner: Option<&Path>, p: &Path) -> bool {
    let d = &f.workspace_deps;
    f.macro_export_files.contains(p)
        || owner.is_some_and(|dir| {
            f.build_input(dir, p)
                || d.ambiguous_dependencies.contains(dir)
                || d.packages
                    .get(dir)
                    .is_some_and(|m| m.proc_macro || m.build_script.as_deref() == Some(p))
        })
}

pub fn is_unjudgeable_file(f: &RustTestFacts, p: &Path) -> bool {
    f.macro_def_files.contains(p)
        || f.unresolved_fixture_readers.contains(p)
        || f.unjudgeable_include_files.contains(p)
        || f.unjudgeable_test_macro_files.contains(p)
        || f.failed.contains(p)
}
