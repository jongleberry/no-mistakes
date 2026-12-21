use super::parse::{ParsedSwiftFile, SwiftDecl};
use super::resolve_lookup::{
    build_target_deps, is_affected_by_broken, DeclKey, LookupIndex, TargetId,
};
use crate::codebase::rules::production_exports_test_only::native::NativeContext;
use crate::codebase::swift::SwiftFactMap;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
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
    parsed: &BTreeMap<PathBuf, (PathBuf, String, ParsedSwiftFile)>,
    broken_targets: &BTreeSet<TargetId>,
) -> SwiftReport {
    let (lookup, exported_imports, testable_importers) = build_lookup(parsed);
    let allowed_deps = build_target_deps(facts);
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
            report.findings.push((file.clone(), decl.line, decl.name.clone()));
        }
    }
    report
}

type LookupBuild = (
    LookupIndex,
    HashMap<String, BTreeSet<String>>,
    HashMap<String, HashSet<TargetId>>,
);

fn build_lookup(parsed: &BTreeMap<PathBuf, (PathBuf, String, ParsedSwiftFile)>) -> LookupBuild {
    let mut decls: BTreeMap<DeclKey, (PathBuf, SwiftDecl)> = BTreeMap::new();
    let mut by_target_name: HashMap<(String, String), Vec<DeclKey>> = HashMap::new();
    let mut reexports: HashMap<DeclKey, String> = HashMap::new();
    let mut exported_imports: HashMap<String, BTreeSet<String>> = HashMap::new();
    let mut testable_importers: HashMap<String, HashSet<TargetId>> = HashMap::new();
    for (file, (pkg_root, target, pf)) in parsed {
        let tid = (pkg_root.clone(), target.clone());
        for imp in &pf.imports {
            if imp.exported {
                exported_imports
                    .entry(target.clone())
                    .or_default()
                    .insert(imp.module.clone());
            }
            if imp.testable {
                testable_importers
                    .entry(imp.module.clone())
                    .or_default()
                    .insert(tid.clone());
            }
        }
        for d in &pf.decls {
            let key = DeclKey { target: tid.clone(), name: d.name.clone() };
            decls.insert(key.clone(), (file.clone(), d.clone()));
            by_target_name
                .entry((target.clone(), d.name.clone()))
                .or_default()
                .push(key);
        }
        for ta in &pf.typealiases {
            reexports.insert(
                DeclKey { target: tid.clone(), name: ta.name.clone() },
                ta.target.clone(),
            );
        }
    }
    (
        LookupIndex { decls, reexports, by_target_name },
        exported_imports,
        testable_importers,
    )
}

fn collect_visible_modules(
    tid: &TargetId,
    pf: &ParsedSwiftFile,
    allowed_deps: &HashMap<TargetId, BTreeSet<String>>,
    exported_imports: &HashMap<String, BTreeSet<String>>,
) -> HashMap<String, bool> {
    let deps = allowed_deps.get(tid);
    let mut visible_modules: HashMap<String, bool> = HashMap::new();
    for imp in &pf.imports {
        if deps.is_some_and(|d| d.contains(&imp.module)) {
            let entry = visible_modules.entry(imp.module.clone()).or_insert(false);
            *entry |= imp.testable;
            let mut queue = VecDeque::from([imp.module.clone()]);
            let mut seen = HashSet::from([imp.module.clone()]);
            while let Some(cur) = queue.pop_front() {
                if let Some(reexp) = exported_imports.get(&cur) {
                    for next in reexp {
                        if seen.insert(next.clone()) {
                            visible_modules.entry(next.clone()).or_insert(false);
                            queue.push_back(next.clone());
                        }
                    }
                }
            }
        }
    }
    visible_modules
}

fn collect_file_consumers(
    ctx: &NativeContext<'_>,
    lookup: &LookupIndex,
    file: &Path,
    tid: &TargetId,
    pf: &ParsedSwiftFile,
    visible_modules: &HashMap<String, bool>,
    sets: &mut ConsumerSets,
) {
    let is_test = ctx.options.test(file);
    let mut record = |key: &DeclKey| {
        let Some((decl_file, _)) = lookup.decls.get(key) else { return };
        if decl_file == file && !is_test {
            sets.same_file.insert(key.clone());
        } else if is_test {
            sets.test.insert(key.clone());
        } else {
            sets.prod.insert(key.clone());
        }
    };
    for (mod_name, sym_name) in &pf.qualified_refs {
        if mod_name == &tid.1 {
            for resolved in lookup.follow_alias(tid, sym_name, visible_modules) {
                record(&resolved);
            }
        } else if let Some(&testable) = visible_modules.get(mod_name) {
            for key in lookup.matching_keys(mod_name, sym_name, tid, testable, visible_modules) {
                record(&key);
            }
        }
    }
    for name in &pf.bare_refs {
        for resolved in lookup.follow_alias(tid, name, visible_modules) {
            record(&resolved);
        }
        for (mod_name, &testable) in visible_modules {
            for key in lookup.matching_keys(mod_name, name, tid, testable, visible_modules) {
                record(&key);
            }
        }
    }
}
