use super::{BTreeMap, BTreeSet, Expr, Pat, Stmt};
use shadowing::shadowed_names;
use syn::{Item, ReturnType, Type, UseTree};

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

    pub fn new(items: &[Item]) -> Self {
        let mut index = Self::default();
        index.add_items(items);
        index
    }

    pub fn inherited(items: &[Item], parent: &Self) -> Self {
        let mut index = parent.clone();
        index.factories.clear();
        for name in shadowed_names(items) {
            index.remove_inherited(&name);
        }
        index.add_items(items);
        index
    }

    fn remove_inherited(&mut self, name: &str) {
        self.pools.remove(name);
        self.unknown_values.remove(name);
        self.opaque.remove(name);
        self.declared.remove(name);
        self.permits.remove(name);
        self.factories.remove(name);
    }

    fn add_items(&mut self, items: &[Item]) {
        self.permits.add(items);
        self.pools.extend(super::imports::pool_names(items));
        for item in items {
            match item {
                Item::Mod(module) => {
                    self.opaque.insert(module.ident.to_string());
                }
                Item::Use(import) => imported_names(&import.tree, &mut self.unknown_values),
                _ => {}
            }
        }
        self.opaque.extend(self.unknown_values.iter().cloned());
        // Resolve chains independent of declaration order. Cycles stop at a fixed point.
        loop {
            let mut changed = false;
            for item in items {
                let Item::Type(alias) = item else { continue };
                changed |= match self.pool_type(&alias.ty) {
                    Origin::Pool => self.pools.insert(alias.ident.to_string()),
                    Origin::Unknown => self.opaque.insert(alias.ident.to_string()),
                    Origin::Other => false,
                };
            }
            if !changed {
                break;
            }
        }
        for item in items {
            if let Item::Fn(f) = item {
                if let ReturnType::Type(_, ty) = &f.sig.output {
                    let outputs = self.outputs(ty.as_ref());
                    self.factories.insert(f.sig.ident.to_string(), outputs);
                    self.factories
                        .insert(format!("self::{}", f.sig.ident), outputs);
                }
            }
        }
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
            Origin::Other if unresolved && !self.declared.contains_key(binding) => {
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
mod receivers;
mod shadowing;
