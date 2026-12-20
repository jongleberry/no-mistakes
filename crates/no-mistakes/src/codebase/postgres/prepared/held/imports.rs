use std::collections::BTreeSet;
use syn::{Item, UseTree};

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
