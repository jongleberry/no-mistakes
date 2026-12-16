use super::ScopedPath;
use syn::ext::IdentExt;

pub(in super::super) struct Binding {
    pub(in super::super) name: String,
    pub(in super::super) path: ScopedPath,
}

fn collect_use(unknown_glob: &mut bool, tree: &syn::UseTree) -> Vec<(Vec<String>, Option<String>)> {
    let mut paths = Vec::new();
    collect(unknown_glob, tree, &mut Vec::new(), &mut paths);
    paths
}

fn collect(
    unknown_glob: &mut bool,
    tree: &syn::UseTree,
    prefix: &mut Vec<String>,
    paths: &mut Vec<(Vec<String>, Option<String>)>,
) {
    match tree {
        syn::UseTree::Path(path) => {
            prefix.push(path.ident.unraw().to_string());
            collect(unknown_glob, &path.tree, prefix, paths);
            prefix.pop();
        }
        syn::UseTree::Group(group) => {
            for member in &group.items {
                collect(unknown_glob, member, prefix, paths);
            }
        }
        syn::UseTree::Name(name) => {
            let path = record(prefix, &name.ident);
            let binding = path.last().filter(|_| path.len() > 1).cloned();
            paths.push((path, binding));
        }
        syn::UseTree::Rename(rename) => {
            let alias = (rename.rename != "_").then(|| rename.rename.unraw().to_string());
            paths.push((record(prefix, &rename.ident), alias));
        }
        syn::UseTree::Glob(_) => {
            *unknown_glob |= !matches!(
                prefix.first().map(String::as_str),
                Some("std" | "core" | "alloc")
            );
            paths.push((prefix.clone(), None));
        }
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
        block: parsed.block,
        scope: parsed.scope.clone(),
        absolute: library != "self",
        import: None,
        segments: vec![if library == "self" {
            "crate".to_owned()
        } else {
            library.clone()
        }],
    };
    if let Some((_, alias)) = &item.rename {
        if *alias != "_" {
            parsed.add_binding(alias.unraw().to_string(), &path);
        }
    }
    parsed.paths.push(path);
}

pub(super) fn record_use(parsed: &mut super::Parsed, usage: &syn::ItemUse) {
    for (segments, alias) in collect_use(&mut parsed.unknown_glob, &usage.tree) {
        let path = ScopedPath {
            block: parsed.block,
            scope: parsed.scope.clone(),
            segments,
            absolute: usage.leading_colon.is_some(),
            import: Some(true),
        };
        if let Some(name) = alias {
            parsed.add_binding(name, &path);
        }
        parsed.paths.push(path);
    }
}

pub(super) fn is_glob_import(item: &syn::Item) -> bool {
    matches!(item, syn::Item::Use(usage) if contains_glob(&usage.tree))
}

fn contains_glob(tree: &syn::UseTree) -> bool {
    match tree {
        syn::UseTree::Glob(_) => true,
        syn::UseTree::Path(path) => contains_glob(&path.tree),
        syn::UseTree::Group(group) => group.items.iter().any(contains_glob),
        _ => false,
    }
}

pub(super) fn visit_block(parsed: &mut super::Parsed, block: &syn::Block) {
    let parent = parsed.block.replace(parsed.blocks.len());
    parsed.blocks.push(super::Block {
        parent,
        bindings: Vec::new(),
        type_names: Vec::new(),
    });
    let enclosing_glob = parsed.include_glob;
    parsed.include_glob |= block
        .stmts
        .iter()
        .any(|stmt| matches!(stmt, syn::Stmt::Item(item) if is_glob_import(item)));
    syn::visit::visit_block(parsed, block);
    parsed.include_glob = enclosing_glob;
    parsed.block = parent;
}
