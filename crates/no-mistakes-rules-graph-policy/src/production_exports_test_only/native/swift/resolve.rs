use super::resolve_build::{build_lookup, collect_visible_modules};
use super::resolve_lookup::{
    build_target_deps, is_affected_by_broken, DeclKey, LookupIndex, TargetId,
};
use crate::production_exports_test_only::native::NativeContext;
use no_mistakes_core::codebase::swift::exports::SwiftExportFacts;
use no_mistakes_core::codebase::swift::SwiftFactMap;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct SwiftReport {
    pub(super) findings: Vec<(PathBuf, usize, String)>,
    pub(super) unanalyzable: Vec<(PathBuf, usize, String)>,
}

#[derive(Default)]
struct ConsumerSets {
    prod: HashSet<DeclKey>,
    test: HashSet<DeclKey>,
    same_file: HashSet<DeclKey>,
}

pub(super) fn analyze(
    ctx: &NativeContext<'_>,
    facts: &SwiftFactMap,
    parsed: &BTreeMap<PathBuf, (PathBuf, String, &SwiftExportFacts)>,
    broken_targets: &BTreeSet<TargetId>,
) -> SwiftReport {
    let allowed_deps = build_target_deps(facts);
    let (lookup, exported_imports, testable_importers) = build_lookup(parsed, &allowed_deps);
    let mut sets = ConsumerSets::default();

    for (file, (pkg_root, target, pf)) in parsed {
        let tid = (pkg_root.clone(), target.clone());
        let visible_modules = collect_visible_modules(&tid, pf, &allowed_deps, &exported_imports);
        collect_file_consumers(ctx, &lookup, file, &tid, pf, &visible_modules, &mut sets);
    }

    let mut report = SwiftReport::default();
    for (key, (file, decl)) in &lookup.decls {
        if !ctx.options.production(file)
            || !ctx.filter.is_match(file)
            || decl.is_entrypoint
            || sets.prod.contains(key)
            || (ctx.options.ignore_exports_used_in_file && sets.same_file.contains(key))
            || is_affected_by_broken(
                &key.target,
                decl.vis,
                &allowed_deps,
                &testable_importers,
                broken_targets,
            )
            || ctx
                .options
                .platform_exports()
                .get(file)
                .is_some_and(|names| names.contains(&decl.name))
        {
            continue;
        }
        if sets.test.contains(key) {
            report
                .findings
                .push((file.clone(), decl.line, decl.name.clone()));
        }
    }
    report
}

fn collect_file_consumers(
    ctx: &NativeContext<'_>,
    lookup: &LookupIndex,
    file: &Path,
    tid: &TargetId,
    pf: &SwiftExportFacts,
    visible_modules: &HashMap<String, bool>,
    sets: &mut ConsumerSets,
) {
    let is_test = ctx.options.test(file);
    let mut record = |key: &DeclKey| {
        let Some((decl_file, _)) = lookup.decls.get(key) else {
            return;
        };
        if decl_file == file && !is_test {
            sets.same_file.insert(key.clone());
        } else if is_test {
            sets.test.insert(key.clone());
        } else {
            sets.prod.insert(key.clone());
        }
    };
    let candidates = |module: Option<&str>, name: &str| {
        let mut out = Vec::new();
        if module.is_none_or(|m| m == tid.1) {
            out.extend(lookup.follow_alias(tid, name));
        }
        for (mod_name, &testable) in visible_modules {
            if module.is_none_or(|m| m == mod_name && m != tid.1) {
                out.extend(lookup.matching_keys(mod_name, name, tid, testable));
            }
        }
        out
    };
    for (mod_name, sym_name) in &pf.qualified_refs {
        for key in candidates(Some(mod_name), sym_name) {
            record(&key);
        }
    }
    for name in &pf.bare_refs {
        for key in candidates(None, name) {
            record(&key);
        }
    }
    for call in &pf.calls {
        for key in lookup.select(candidates(call.module.as_deref(), &call.name), call) {
            record(&key);
        }
    }
}
