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
                let visible = self
                    .decls
                    .get(rk)
                    .is_none_or(|(_, d)| can_see(consumer, &rk.target, d.vis, testable));
                if !visible {
                    continue;
                }
                if let Some(resolved) = self.resolve_target_expr(
                    &rk.target,
                    target_expr,
                    visible_modules,
                    &mut HashSet::from([rk.clone()]),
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
    ) -> Vec<DeclKey> {
        let mut out = Vec::new();
        let key = DeclKey { target: tid.clone(), name: name.to_owned() };
        if self.decls.contains_key(&key) {
            out.push(key.clone());
        }
        if let Some(expr) = self.reexports.get(&key) {
            if let Some(resolved) =
                self.resolve_target_expr(tid, expr, visible_modules, &mut HashSet::from([key]))
            {
                out.push(resolved);
            }
        }
        out
    }

    fn resolve_target_expr(
        &self,
        tid: &TargetId,
        expr: &str,
        visible_modules: &HashMap<String, bool>,
        visited: &mut HashSet<DeclKey>,
    ) -> Option<DeclKey> {
        let key = self.lookup_target_key(tid, expr, visible_modules)?;
        if visited.insert(key.clone()) {
            if let Some(next) = self.reexports.get(&key) {
                return self.resolve_target_expr(&key.target, next, visible_modules, visited);
            }
        }
        self.decls.contains_key(&key).then_some(key)
    }

    fn lookup_target_key(
        &self,
        tid: &TargetId,
        expr: &str,
        visible_modules: &HashMap<String, bool>,
    ) -> Option<DeclKey> {
        if let Some((m, sym)) = expr.split_once('.') {
            return self
                .by_target_name
                .get(&(m.to_owned(), sym.to_owned()))
                .and_then(|keys| keys.first().cloned());
        }
        let local = DeclKey { target: tid.clone(), name: expr.to_owned() };
        if self.reexports.contains_key(&local) || self.decls.contains_key(&local) {
            return Some(local);
        }
        visible_modules.keys().find_map(|m| {
            self.by_target_name
                .get(&(m.clone(), expr.to_owned()))?
                .first()
                .cloned()
        })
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
    testable_importers: &HashMap<String, HashSet<TargetId>>,
    broken: &BTreeSet<TargetId>,
) -> bool {
    if broken.contains(owner) {
        return true;
    }
    broken.iter().any(|b| {
        if !deps.get(b).is_some_and(|d| d.contains(&owner.1)) {
            return false;
        }
        match vis {
            SwiftVis::Public => true,
            SwiftVis::Package => b.0 == owner.0,
            SwiftVis::Internal => testable_importers
                .get(&owner.1)
                .is_some_and(|targets| targets.contains(b)),
        }
    })
}
