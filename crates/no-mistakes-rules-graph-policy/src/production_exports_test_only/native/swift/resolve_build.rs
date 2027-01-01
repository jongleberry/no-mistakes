use super::resolve_lookup::{AliasTarget, DeclKey, LookupIndex, TargetId};
use no_mistakes_core::codebase::swift::exports::{SwiftDecl, SwiftExportFacts};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::PathBuf;

type Parsed<'a> = BTreeMap<PathBuf, (PathBuf, String, &'a SwiftExportFacts)>;
type LookupBuild = (
    LookupIndex,
    HashMap<String, BTreeSet<String>>,
    HashMap<String, HashSet<TargetId>>,
);

pub(super) fn build_lookup(
    parsed: &Parsed<'_>,
    allowed_deps: &HashMap<TargetId, BTreeSet<String>>,
) -> LookupBuild {
    let mut decls: BTreeMap<DeclKey, (PathBuf, SwiftDecl)> = BTreeMap::new();
    let mut by_target_name: HashMap<(String, String), Vec<DeclKey>> = HashMap::new();
    let mut reexports: HashMap<DeclKey, AliasTarget> = HashMap::new();
    let mut exported_imports: HashMap<String, BTreeSet<String>> = HashMap::new();
    let mut testable_importers: HashMap<String, HashSet<TargetId>> = HashMap::new();
    for (pkg_root, target, pf) in parsed.values() {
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
    }
    for (file, (pkg_root, target, pf)) in parsed {
        let tid = (pkg_root.clone(), target.clone());
        let visible = collect_visible_modules(&tid, pf, allowed_deps, &exported_imports);
        for d in &pf.decls {
            let keys = by_target_name
                .entry((target.clone(), d.name.clone()))
                .or_default();
            let key = DeclKey {
                target: tid.clone(),
                name: d.name.clone(),
                ordinal: keys.len(),
            };
            keys.push(key.clone());
            if let Some(ta) = pf
                .typealiases
                .iter()
                .find(|ta| ta.name == d.name && ta.line == d.line)
            {
                reexports.insert(
                    key.clone(),
                    AliasTarget {
                        expr: ta.target.clone(),
                        visible: visible.clone(),
                    },
                );
            }
            decls.insert(key, (file.clone(), d.clone()));
        }
    }
    (
        LookupIndex {
            decls,
            reexports,
            by_target_name,
        },
        exported_imports,
        testable_importers,
    )
}

pub(super) fn collect_visible_modules(
    tid: &TargetId,
    pf: &SwiftExportFacts,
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
