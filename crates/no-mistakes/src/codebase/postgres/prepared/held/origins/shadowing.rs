use std::collections::BTreeSet;
use syn::{Item, UseTree};

fn use_leaves(tree: &UseTree, path: &mut Vec<String>, leaves: &mut Vec<(String, bool)>) {
    match tree {
        UseTree::Group(group) => {
            for item in &group.items {
                use_leaves(item, path, leaves);
            }
        }
        UseTree::Path(item) => {
            path.push(item.ident.to_string());
            use_leaves(&item.tree, path, leaves);
            path.pop();
        }
        UseTree::Name(name) => {
            let same_parent_name = path.len() == 1 && path[0] == "super";
            leaves.push((name.ident.to_string(), same_parent_name));
        }
        UseTree::Rename(rename) => {
            let same_parent_name =
                path.len() == 1 && path[0] == "super" && rename.ident == rename.rename;
            leaves.push((rename.rename.to_string(), same_parent_name));
        }
        UseTree::Glob(_) => {}
    }
}

pub(super) fn shadowed_names(items: &[Item]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for item in items {
        match item {
            Item::Type(alias) => {
                names.insert(alias.ident.to_string());
            }
            Item::Struct(item) => {
                names.insert(item.ident.to_string());
            }
            Item::Enum(item) => {
                names.insert(item.ident.to_string());
            }
            Item::Use(import) => {
                let mut path = Vec::new();
                let mut leaves = Vec::new();
                use_leaves(&import.tree, &mut path, &mut leaves);
                names.extend(
                    leaves
                        .into_iter()
                        .filter_map(|(name, same_parent_name)| (!same_parent_name).then_some(name)),
                );
            }
            _ => {}
        }
    }
    names
}
