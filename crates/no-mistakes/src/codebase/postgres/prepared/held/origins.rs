use super::{BTreeMap, BTreeSet, Expr, Item, Pat, Stmt};
use syn::{ReturnType, Type, UseTree};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    Pool,
    Unknown,
    Other,
}

#[derive(Default, Clone)]
pub(super) struct Origins {
    pub pools: BTreeSet<String>,
    pub(super) unknown_values: BTreeSet<String>,
    opaque: BTreeSet<String>,
    declared: BTreeMap<String, Origin>,
    permits: permits::Permits,
    factories: BTreeMap<String, (Origin, Origin)>,
}

// An explicit import can re-export a pool from any crate. Known SQLx types
// take precedence in pool_type, while other imports remain unresolved.
fn imported_names(tree: &UseTree, names: &mut BTreeSet<String>) {
    match tree {
        UseTree::Group(group) => {
            for item in &group.items {
                imported_names(item, names);
            }
        }
        UseTree::Path(path) => imported_names(&path.tree, names),
        UseTree::Name(n) => {
            names.insert(n.ident.to_string());
        }
        UseTree::Rename(r) => {
            names.insert(r.rename.to_string());
        }
        UseTree::Glob(_) => {}
    }
}

impl Origins {
    fn pool_type(&self, ty: &Type) -> Origin {
        let ty = super::imports::deref(ty);
        if self.permits.is_semaphore(ty) {
            return Origin::Other;
        }
        if super::imports::is_pool(ty, &self.pools) {
            return Origin::Pool;
        }
        if let Type::Path(p) = ty {
            let head = p.path.segments[0].ident.to_string();
            if self.opaque.contains(&head) || matches!(head.as_str(), "crate" | "self" | "super") {
                return Origin::Unknown;
            }
        }
        Origin::Other
    }

    pub fn new(file: &syn::File) -> Self {
        let mut index = Self {
            permits: permits::Permits::new(file),
            pools: super::imports::pool_names(file),
            ..Self::default()
        };
        for item in &file.items {
            match item {
                Item::Mod(module) => {
                    index.opaque.insert(module.ident.to_string());
                }
                Item::Use(import) => imported_names(&import.tree, &mut index.unknown_values),
                _ => {}
            }
        }
        index.opaque.extend(index.unknown_values.iter().cloned());
        // Resolve chains independent of declaration order. Cycles stop at a fixed point.
        loop {
            let mut changed = false;
            for item in &file.items {
                let Item::Type(alias) = item else { continue };
                changed |= match index.pool_type(&alias.ty) {
                    Origin::Pool => index.pools.insert(alias.ident.to_string()),
                    Origin::Unknown => index.opaque.insert(alias.ident.to_string()),
                    Origin::Other => false,
                };
            }
            if !changed {
                break;
            }
        }
        for item in &file.items {
            if let Item::Fn(f) = item {
                if let ReturnType::Type(_, ty) = &f.sig.output {
                    let outputs = index.outputs(ty);
                    index.factories.insert(f.sig.ident.to_string(), outputs);
                    index
                        .factories
                        .insert(format!("self::{}", f.sig.ident), outputs);
                }
            }
        }
        index
    }

    pub fn rebind(
        &mut self,
        binding: &str,
        stmt: &Stmt,
        expr: &Expr,
        fresh: usize,
        params: &mut BTreeMap<String, usize>,
    ) {
        let source = super::name(expr);
        let previous = source.as_ref().and_then(|n| params.get(n)).copied();
        let unresolved = source.is_some_and(|n| self.unknown_values.contains(&n));
        params.remove(binding);
        self.unknown_values.remove(binding);
        let origin = self.binding(binding, stmt, expr);
        self.factories.remove(binding);
        match origin {
            Origin::Pool => {
                params.insert(binding.into(), previous.unwrap_or(fresh));
            }
            Origin::Unknown => {
                self.unknown_values.insert(binding.into());
            }
            Origin::Other if self.declared.contains_key(binding) => {}
            Origin::Other if unresolved => {
                self.unknown_values.insert(binding.into());
            }
            Origin::Other => {
                if let Some(id) = previous {
                    params.insert(binding.into(), id);
                }
            }
        }
    }
}

mod factories;
mod permits;
