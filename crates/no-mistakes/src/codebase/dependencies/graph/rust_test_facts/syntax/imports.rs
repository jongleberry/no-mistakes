use super::ScopedPath;
use syn::ext::IdentExt;

pub(in super::super) struct Binding {
    pub(in super::super) name: String,
    pub(in super::super) path: ScopedPath,
}

pub(super) fn collect_use(tree: &syn::UseTree) -> Vec<(Vec<String>, Option<String>)> {
    let mut paths = Vec::new();
    collect(tree, &mut Vec::new(), &mut paths);
    paths
}

fn collect(
    tree: &syn::UseTree,
    prefix: &mut Vec<String>,
    paths: &mut Vec<(Vec<String>, Option<String>)>,
) {
    match tree {
        syn::UseTree::Path(path) => {
            prefix.push(path.ident.unraw().to_string());
            collect(&path.tree, prefix, paths);
            prefix.pop();
        }
        syn::UseTree::Group(group) => {
            for member in &group.items {
                collect(member, prefix, paths);
            }
        }
        syn::UseTree::Name(name) => {
            let path = record(prefix, &name.ident);
            let binding = path
                .last()
                .filter(|_| path.len() > 1 || !prefix.is_empty())
                .cloned();
            paths.push((path, binding));
        }
        syn::UseTree::Rename(rename) => {
            let alias = (rename.rename != "_").then(|| rename.rename.unraw().to_string());
            paths.push((record(prefix, &rename.ident), alias));
        }
        syn::UseTree::Glob(_) => paths.push((prefix.clone(), None)),
    }
}

fn record(prefix: &[String], ident: &syn::Ident) -> Vec<String> {
    let mut path = prefix.to_vec();
    if *ident != "self" || path.is_empty() {
        path.push(ident.unraw().to_string());
    }
    path
}

pub(super) fn extern_crate(parsed: &mut super::Parsed, item: &syn::ItemExternCrate) {
    let library = item.ident.unraw().to_string();
    let path = ScopedPath {
        scope: parsed.scope.clone(),
        absolute: library != "self",
        import: false,
        segments: vec![if library == "self" {
            "crate".to_owned()
        } else {
            library.clone()
        }],
    };
    if parsed.block_depth == 0 {
        if let Some((_, alias)) = &item.rename {
            if *alias != "_" {
                parsed.bindings.push(Binding {
                    name: alias.unraw().to_string(),
                    path: path.clone(),
                });
            }
        }
    }
    parsed.paths.push(path);
}
