use super::{awaited, BTreeMap, BTreeSet, Expr, Item, Pat, Stmt};
use syn::{ReturnType, Type, UseTree};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    Pool,
    Unknown,
    Other,
}

#[derive(Default)]
pub(super) struct Origins {
    pub pools: BTreeSet<String>,
    opaque: BTreeSet<String>,
    factories: BTreeMap<String, Origin>,
}

fn local_imports(
    tree: &UseTree,
    local: bool,
    modules: &BTreeSet<String>,
    names: &mut BTreeSet<String>,
) {
    match tree {
        UseTree::Group(group) => {
            for item in &group.items {
                local_imports(item, local, modules, names);
            }
        }
        UseTree::Path(path)
            if local
                || modules.contains(&path.ident.to_string())
                || matches!(path.ident.to_string().as_str(), "crate" | "self" | "super") =>
        {
            local_imports(&path.tree, true, modules, names);
        }
        UseTree::Name(n) if local => {
            names.insert(n.ident.to_string());
        }
        UseTree::Rename(r) if local => {
            names.insert(r.rename.to_string());
        }
        _ => {}
    }
}

impl Origins {
    fn pool_type(&self, ty: &Type) -> Origin {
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
            pools: super::imports::pool_names(file),
            ..Self::default()
        };
        let modules = file
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Mod(module) => Some(module.ident.to_string()),
                _ => None,
            })
            .collect::<BTreeSet<_>>();
        index.opaque.extend(modules.iter().cloned());
        for item in &file.items {
            if let Item::Use(import) = item {
                local_imports(&import.tree, false, &modules, &mut index.opaque);
            }
        }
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
                    index
                        .factories
                        .insert(f.sig.ident.to_string(), index.pool_type(ty));
                }
            }
        }
        index
    }

    pub fn unknown_params(&self, f: &syn::ItemFn) -> BTreeSet<String> {
        f.sig
            .inputs
            .iter()
            .filter_map(|arg| {
                let syn::FnArg::Typed(arg) = arg else {
                    return None;
                };
                let Pat::Ident(id) = &*arg.pat else {
                    return None;
                };
                (self.pool_type(super::imports::deref(&arg.ty)) == Origin::Unknown)
                    .then(|| id.ident.to_string())
            })
            .collect()
    }

    pub fn rebind(
        &self,
        binding: &str,
        stmt: &Stmt,
        expr: &Expr,
        fresh: usize,
        params: &mut BTreeMap<String, usize>,
        unknown: &mut BTreeSet<String>,
    ) {
        let source = super::name(expr);
        let previous = source.as_ref().and_then(|n| params.get(n)).copied();
        let unresolved = source.is_some_and(|n| unknown.contains(&n));
        params.remove(binding);
        unknown.remove(binding);
        match self.binding(stmt, expr) {
            Origin::Pool => {
                params.insert(binding.into(), previous.unwrap_or(fresh));
            }
            Origin::Unknown => {
                unknown.insert(binding.into());
            }
            Origin::Other if unresolved => {
                unknown.insert(binding.into());
            }
            Origin::Other => {
                if let Some(id) = previous {
                    params.insert(binding.into(), id);
                }
            }
        }
    }

    fn binding(&self, stmt: &Stmt, expr: &Expr) -> Origin {
        if let Stmt::Local(local) = stmt {
            if let Pat::Type(p) = &local.pat {
                return self.pool_type(&p.ty);
            }
        }
        let inner = match expr {
            Expr::Try(t) => &*t.expr,
            _ => expr,
        };
        let Expr::Call(call) = awaited(inner).unwrap_or(inner) else {
            return Origin::Other;
        };
        // A fallible factory returns a wrapper, not the binding's concrete type.
        if matches!(expr, Expr::Try(_)) {
            return Origin::Unknown;
        }
        let Expr::Path(path) = &*call.func else {
            return Origin::Unknown;
        };
        path.path
            .get_ident()
            .and_then(|id| self.factories.get(&id.to_string()))
            .copied()
            .unwrap_or(Origin::Unknown)
    }
}
