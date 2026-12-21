use std::collections::{BTreeMap, BTreeSet};
use syn::{FnArg, Item, ItemFn, Pat, Type, UseTree};

pub(super) fn pools(f: &ItemFn, imports: &BTreeSet<String>) -> BTreeMap<String, usize> {
    let mut result = BTreeMap::new();
    for (i, arg) in f.sig.inputs.iter().enumerate() {
        let FnArg::Typed(arg) = arg else { continue };
        let Pat::Ident(id) = &*arg.pat else { continue };
        if is_pool(deref(&arg.ty), imports) {
            result.insert(id.ident.to_string(), i);
        }
    }
    result
}

pub(super) fn deref(mut ty: &Type) -> &Type {
    while let Type::Reference(r) = ty {
        ty = &r.elem;
    }
    ty
}

pub(super) fn is_pool(ty: &Type, imports: &BTreeSet<String>) -> bool {
    let Type::Path(p) = ty else { return false };
    let parts = p.path.segments.iter().map(|s| s.ident.to_string());
    parts.clone().eq(["sqlx", "PgPool"])
        || parts.eq(["sqlx", "postgres", "PgPool"])
        || p.path
            .get_ident()
            .is_some_and(|id| imports.contains(&id.to_string()))
}

pub(super) fn pool_names(file: &syn::File) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for item in &file.items {
        if let Item::Use(import) = item {
            collect(&import.tree, "", &mut names);
        }
    }
    names
}

fn collect(tree: &UseTree, prefix: &str, names: &mut BTreeSet<String>) {
    let pool_module = matches!(prefix, "sqlx" | "sqlx::postgres");
    match tree {
        UseTree::Group(group) => {
            for item in &group.items {
                collect(item, prefix, names);
            }
        }
        UseTree::Path(path) if prefix.is_empty() && path.ident == "sqlx" => {
            collect(&path.tree, "sqlx", names);
        }
        UseTree::Path(path) if prefix == "sqlx" && path.ident == "postgres" => {
            collect(&path.tree, "sqlx::postgres", names);
        }
        UseTree::Name(name) if pool_module && name.ident == "PgPool" => {
            names.insert(name.ident.to_string());
        }
        UseTree::Rename(rename) if pool_module && rename.ident == "PgPool" => {
            names.insert(rename.rename.to_string());
        }
        _ => {}
    }
}
