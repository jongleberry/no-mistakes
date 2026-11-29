use super::ScopedPath;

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
            prefix.push(path.ident.to_string());
            collect(&path.tree, prefix, paths);
            prefix.pop();
        }
        syn::UseTree::Group(group) => {
            for member in &group.items {
                collect(member, prefix, paths);
            }
        }
        syn::UseTree::Name(name) => paths.push((record(prefix, &name.ident), None)),
        syn::UseTree::Rename(rename) => {
            let alias = (rename.rename != "_").then(|| rename.rename.to_string());
            paths.push((record(prefix, &rename.ident), alias));
        }
        syn::UseTree::Glob(_) => paths.push((prefix.clone(), None)),
    }
}

fn record(prefix: &[String], ident: &syn::Ident) -> Vec<String> {
    let mut path = prefix.to_vec();
    if *ident != "self" || path.is_empty() {
        path.push(ident.to_string());
    }
    path
}
