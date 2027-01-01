use no_mistakes_core::codebase::swift::exports::{SwiftDecl, SwiftVis};
use no_mistakes_core::codebase::swift::SwiftFactMap;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

pub(super) type TargetId = (PathBuf, String);

/// Overloads share a target and name, so `ordinal` keeps each declaration distinct.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct DeclKey {
    pub(super) target: TargetId,
    pub(super) name: String,
    pub(super) ordinal: usize,
}

/// A typealias target, resolved against the modules visible where the alias is declared.
pub(super) struct AliasTarget {
    pub(super) expr: String,
    pub(super) visible: HashMap<String, bool>,
}

pub(super) struct LookupIndex {
    pub(super) decls: BTreeMap<DeclKey, (PathBuf, SwiftDecl)>,
    pub(super) reexports: HashMap<DeclKey, AliasTarget>,
    pub(super) by_target_name: HashMap<(String, String), Vec<DeclKey>>,
}

impl LookupIndex {
    pub(super) fn matching_keys(
        &self,
        mod_name: &str,
        sym_name: &str,
        consumer: &TargetId,
        testable: bool,
    ) -> Vec<DeclKey> {
        let mut out = Vec::new();
        for key in self.keys_named(mod_name, sym_name) {
            if let Some((_, d)) = self.decls.get(key) {
                if can_see(consumer, &key.target, d.vis, testable) {
                    out.push(key.clone());
                }
            }
            if let Some(alias) = self.reexports.get(key) {
                let visible = self
                    .decls
                    .get(key)
                    .is_none_or(|(_, d)| can_see(consumer, &key.target, d.vis, testable));
                if !visible {
                    continue;
                }
                let mut visited = HashSet::from([key.clone()]);
                out.extend(self.resolve_target_expr(&key.target, alias, &mut visited));
            }
        }
        out
    }

    pub(super) fn follow_alias(&self, tid: &TargetId, name: &str) -> Vec<DeclKey> {
        let mut out = Vec::new();
        for key in self.keys_named(&tid.1, name).filter(|k| &k.target == tid) {
            if self.decls.contains_key(key) {
                out.push(key.clone());
            }
            if let Some(alias) = self.reexports.get(key) {
                let mut visited = HashSet::from([key.clone()]);
                out.extend(self.resolve_target_expr(tid, alias, &mut visited));
            }
        }
        out
    }

    fn keys_named(&self, module: &str, name: &str) -> impl Iterator<Item = &DeclKey> {
        self.by_target_name
            .get(&(module.to_owned(), name.to_owned()))
            .into_iter()
            .flatten()
    }

    fn resolve_target_expr(
        &self,
        tid: &TargetId,
        alias: &AliasTarget,
        visited: &mut HashSet<DeclKey>,
    ) -> Option<DeclKey> {
        let key = self.lookup_target_key(tid, alias)?;
        if visited.insert(key.clone()) {
            if let Some(next) = self.reexports.get(&key) {
                return self.resolve_target_expr(&key.target, next, visited);
            }
        }
        self.decls.contains_key(&key).then_some(key)
    }

    fn lookup_target_key(&self, tid: &TargetId, alias: &AliasTarget) -> Option<DeclKey> {
        let expr = alias.expr.as_str();
        if let Some((m, sym)) = expr.split_once('.') {
            return self.keys_named(m, sym).next().cloned();
        }
        let local = self.keys_named(&tid.1, expr).find(|k| &k.target == tid);
        local
            .or_else(|| {
                alias
                    .visible
                    .keys()
                    .find_map(|m| self.keys_named(m, expr).next())
            })
            .cloned()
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
