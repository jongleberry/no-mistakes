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

pub(super) fn requires_crate_rebuild(f: &RustTestFacts, owner: Option<&Path>, p: &Path) -> bool {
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

pub(super) fn is_unjudgeable_file(f: &RustTestFacts, p: &Path) -> bool {
    f.macro_def_files.contains(p)
        || f.unresolved_fixture_readers.contains(p)
        || f.unjudgeable_include_files.contains(p)
        || f.unjudgeable_test_macro_files.contains(p)
        || f.failed.contains(p)
}

pub(in crate::tests::configured_plan) fn classify_cargo_alias(
    ctx: &super::CargoTriggerContext<'_>,
    real_path: &Path,
    alias: &Path,
    full_suite_reasons: &mut Vec<String>,
    pkg_triggers: &mut BTreeMap<PathBuf, (String, Vec<PathBuf>)>,
) -> bool {
    let real_rel = crate::tests::plan::relative_path(ctx.root, real_path);
    if ctx.traced.contains(&real_rel) {
        return false;
    }
    let alias_rel = crate::tests::plan::relative_path(ctx.root, alias);
    let owner = super::owner_pkg_dir(ctx.facts, ctx.view, alias);
    let is_manifest = alias.file_name().and_then(|n| n.to_str()) == Some("Cargo.toml");
    let is_fixture = ctx.untraced_fixture(&alias_rel);
    let needs_rebuild = requires_crate_rebuild(ctx.facts, owner.as_deref(), alias);
    if !is_manifest && !is_fixture && !needs_rebuild {
        return false;
    }
    let reason = if is_manifest {
        format!("`{real_rel}` manifest changed")
    } else if needs_rebuild {
        format!("`{real_rel}` requires dependent crate rebuild")
    } else {
        format!("fixture `{real_rel}` matched no static Cargo test reference")
    };
    match owner {
        Some(pkg) => {
            let list = if is_fixture {
                vec![pkg.clone()]
            } else {
                ctx.facts.workspace_deps.transitive_dependents(&pkg)
            };
            record_pkg_trigger(pkg_triggers, pkg, reason, list);
        }
        None => full_suite_reasons.push(reason),
    }
    true
}
