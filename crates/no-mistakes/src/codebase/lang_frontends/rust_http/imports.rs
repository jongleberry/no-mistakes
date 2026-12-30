use std::collections::{HashMap, HashSet};
use syn::UseTree;

#[derive(Clone, Debug, Default)]
pub(super) struct Imports {
    names: HashMap<String, Vec<String>>,
    globs: Vec<Vec<String>>,
}

impl Imports {
    pub(super) fn merge(&mut self, other: &Self) {
        self.globs.extend(other.globs.iter().cloned());
        for (name, path) in &other.names {
            let current = self
                .names
                .entry(name.clone())
                .or_insert_with(|| path.clone());
            if current != path {
                // Conflicting conditional imports cannot prove a unique handler.
                current.clear();
            }
        }
    }

    pub(super) fn with_block(&self, block: &syn::Block) -> Option<Self> {
        let mut inner = None;
        for stmt in &block.stmts {
            if let syn::Stmt::Item(syn::Item::Use(item)) = stmt {
                collect_use_aliases(
                    &item.tree,
                    &mut Vec::new(),
                    inner.get_or_insert_with(|| self.clone()),
                );
            }
        }
        inner
    }
}

pub(super) type ScopedUseAliases = HashMap<Vec<String>, Imports>;

fn absolute(scope: &[String], path: &[String]) -> Option<Vec<String>> {
    let mut base = scope.to_vec();
    for part in path {
        match part.as_str() {
            "crate" => base.clear(),
            "self" => (),
            "super" => {
                base.pop()?;
            }
            _ => base.push(part.clone()),
        }
    }
    Some(base)
}

pub(super) struct Lookup<'a> {
    pub(super) scopes: &'a ScopedUseAliases,
    pub(super) scope: &'a [String],
    pub(super) block: Option<&'a Imports>,
}

impl Lookup<'_> {
    pub(super) fn resolve<T: Eq>(
        &self,
        path: &[String],
        find: impl Fn(&[String]) -> Option<T>,
    ) -> Result<Option<T>, ()> {
        // Follow re-exports once per distinct scope and path. A second distinct
        // match is ambiguous even if one of the handlers is in the caller's file.
        let mut hit = None;
        let mut seen = HashSet::new();
        let mut stack = vec![(self.scope.to_vec(), path.to_vec(), self.block)];
        while let Some((scope, path, block)) = stack.pop() {
            let Some(first) = path.first() else { continue };
            if !seen.insert((scope.clone(), path.clone())) {
                continue;
            }
            // Malformed self-expanding aliases can grow the path indefinitely.
            if seen.len() > 128 {
                return Err(());
            }
            let imports = block.or_else(|| self.scopes.get(&scope));
            if let Some(alias) = imports.and_then(|i| i.names.get(first)) {
                if alias.is_empty() {
                    return Err(());
                }
                let mut target = alias.clone();
                target.extend_from_slice(&path[1..]);
                if target != path {
                    stack.push((scope, target, None));
                    continue;
                }
            }
            let Some(full) = absolute(&scope, &path) else {
                continue;
            };
            if let Some(candidate) = find(&full) {
                if hit.as_ref().is_some_and(|prior| prior != &candidate) {
                    return Err(());
                }
                hit = Some(candidate);
                continue;
            }
            if path.len() > 1 {
                if let Some((name, module)) = full.split_last() {
                    stack.push((module.to_vec(), vec![name.clone()], None));
                }
            }
            if matches!(first.as_str(), "crate" | "self" | "super") {
                continue;
            }
            if let Some(imports) = imports {
                for glob in &imports.globs {
                    if let Some(module) = absolute(&scope, glob) {
                        stack.push((module, path.clone(), None));
                    }
                }
            }
        }
        Ok(hit)
    }
}

pub(super) fn collect_use_aliases(tree: &UseTree, prefix: &mut Vec<String>, out: &mut Imports) {
    match tree {
        UseTree::Path(p) => {
            prefix.push(p.ident.to_string());
            collect_use_aliases(&p.tree, prefix, out);
            prefix.pop();
        }
        UseTree::Name(n) => {
            if n.ident != "self" {
                let mut full = prefix.clone();
                full.push(n.ident.to_string());
                out.names.insert(n.ident.to_string(), full);
            } else if let Some(module) = prefix.last() {
                out.names.insert(module.clone(), prefix.clone());
            }
        }
        UseTree::Rename(r) => {
            let mut full = prefix.clone();
            if r.ident != "self" {
                full.push(r.ident.to_string());
            }
            out.names.insert(r.rename.to_string(), full);
        }
        UseTree::Group(g) => {
            for item in &g.items {
                collect_use_aliases(item, prefix, out);
            }
        }
        UseTree::Glob(_) => out.globs.push(prefix.clone()),
    }
}
