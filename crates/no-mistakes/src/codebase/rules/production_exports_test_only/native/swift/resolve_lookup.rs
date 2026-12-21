use super::parse::{SwiftDecl, SwiftVis};
use crate::codebase::swift::SwiftFactMap;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

pub(super) type TargetId = (PathBuf, String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct DeclKey {
    pub(super) target: TargetId,
    pub(super) name: String,
}

pub(super) struct LookupIndex {
    pub(super) decls: BTreeMap<DeclKey, (PathBuf, SwiftDecl)>,
    pub(super) reexports: HashMap<DeclKey, String>,
    pub(super) by_target_name: HashMap<(String, String), Vec<DeclKey>>,
}

impl LookupIndex {
    pub(super) fn matching_keys(
        &self,
        mod_name: &str,
        sym_name: &str,
        consumer: &TargetId,
        testable: bool,
        visible_modules: &HashMap<String, bool>,
    ) -> Vec<DeclKey> {
        let mut out = Vec::new();
        if let Some(keys) = self.by_target_name.get(&(mod_name.to_owned(), sym_name.to_owned())) {
            for key in keys {
                if let Some((_, d)) = self.decls.get(key) {
                    if can_see(consumer, &key.target, d.vis, testable) {
                        out.push(key.clone());
                    }
                }
            }
        }
        for (rk, target_expr) in &self.reexports {
            if rk.target.1 == mod_name && rk.name == sym_name {
                if let Some(resolved) = self.resolve_target_expr(
                    &rk.target,
                    target_expr,
                    visible_modules,
                    &mut HashSet::new(),
                ) {
                    out.push(resolved);
                }
            }
        }
        out
    }

    pub(super) fn follow_alias(
        &self,
        tid: &TargetId,
        name: &str,
        visible_modules: &HashMap<String, bool>,
    ) -> Option<DeclKey> {
        let key = DeclKey { target: tid.clone(), name: name.to_owned() };
        if self.decls.contains_key(&key) {
            return Some(key);
        }
        let expr = self.reexports.get(&key)?;
        self.resolve_target_expr(tid, expr, visible_modules, &mut HashSet::from([key]))
    }

    fn resolve_target_expr(
        &self,
        tid: &TargetId,
        expr: &str,
        visible_modules: &HashMap<String, bool>,
        visited: &mut HashSet<DeclKey>,
    ) -> Option<DeclKey> {
        let (mod_opt, sym) = expr.split_once('.').map_or((None, expr), |(m, s)| (Some(m), s));
        if let Some(m) = mod_opt {
            return self
                .by_target_name
                .get(&(m.to_owned(), sym.to_owned()))
                .and_then(|keys| keys.first().cloned());
        }
        let local = DeclKey { target: tid.clone(), name: sym.to_owned() };
        if self.decls.contains_key(&local) {
            return Some(local);
        }
        if visited.insert(local.clone()) {
            if let Some(next) = self.reexports.get(&local) {
                return self.resolve_target_expr(tid, next, visible_modules, visited);
            }
        }
        for m in visible_modules.keys() {
            if let Some(keys) = self.by_target_name.get(&(m.clone(), sym.to_owned())) {
                if let Some(first) = keys.first() {
                    return Some(first.clone());
                }
            }
        }
        None
    }
}

fn can_see(consumer: &TargetId, owner: &TargetId, vis: SwiftVis, testable: bool) -> bool {
    if consumer == owner {
        return true;
    }
    match vis {
        SwiftVis::Public => true,
        SwiftVis::Package => consumer.0 == owner.0,
        SwiftVis::Internal => testable,
    }
}

pub(super) fn build_target_deps(facts: &SwiftFactMap) -> HashMap<TargetId, BTreeSet<String>> {
    let mut product_targets: HashMap<String, Vec<String>> = HashMap::new();
    for pkg in &facts.packages {
        for (prod, targets) in &pkg.products {
            product_targets
                .entry(prod.clone())
                .or_default()
                .extend(targets.iter().cloned());
        }
    }
    let mut out = HashMap::new();
    for pkg in &facts.packages {
        for (name, meta) in &pkg.targets {
            let mut deps = BTreeSet::new();
            for dep in &meta.dependencies {
                deps.insert(dep.clone());
                if let Some(targets) = product_targets.get(dep) {
                    deps.extend(targets.iter().cloned());
                }
            }
            out.insert((pkg.package_root.clone(), name.clone()), deps);
        }
    }
    out
}

pub(super) fn is_affected_by_broken(
    owner: &TargetId,
    vis: SwiftVis,
    deps: &HashMap<TargetId, BTreeSet<String>>,
    broken: &BTreeSet<TargetId>,
) -> bool {
    if broken.contains(owner) {
        return true;
    }
    matches!(vis, SwiftVis::Public | SwiftVis::Package)
        && broken.iter().any(|b| {
            deps.get(b).is_some_and(|d| d.contains(&owner.1))
                && (vis == SwiftVis::Public || b.0 == owner.0)
        })
}
