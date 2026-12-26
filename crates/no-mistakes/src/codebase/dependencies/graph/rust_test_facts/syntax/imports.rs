use super::names::visibility;
use super::{GlobUse, ScopedPath};
use syn::ext::IdentExt;

pub(in super::super) struct Binding {
    pub(in super::super) name: String,
    pub(in super::super) path: ScopedPath,
    pub(in super::super) visible: super::Visible,
}

pub(super) enum Alias {
    Name(String),
    /// `use name;` makes a `macro_rules!` macro of this module an item.
    Own(String),
    Glob,
    Hidden,
}

pub(super) fn collect_use(tree: &syn::UseTree) -> Vec<(Vec<String>, Alias)> {
    let mut paths = Vec::new();
    collect(tree, &mut Vec::new(), &mut paths);
    paths
}

fn collect(tree: &syn::UseTree, prefix: &mut Vec<String>, paths: &mut Vec<(Vec<String>, Alias)>) {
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
            let bound = name.ident.unraw().to_string();
            let alias = match path.len() {
                1 => Alias::Own(bound),
                _ => path.last().cloned().map_or(Alias::Hidden, Alias::Name),
            };
            paths.push((path, alias));
        }
        syn::UseTree::Rename(rename) => {
            let alias = match rename.rename.unraw().to_string() {
                name if name == "_" => Alias::Hidden,
                name => Alias::Name(name),
            };
            paths.push((record(prefix, &rename.ident), alias));
        }
        syn::UseTree::Glob(_) => paths.push((prefix.clone(), Alias::Glob)),
    }
}

fn record(prefix: &[String], ident: &syn::Ident) -> Vec<String> {
    let mut path = prefix.to_vec();
    if *ident != "self" || path.is_empty() {
        path.push(ident.unraw().to_string());
    }
    path
}

// An extern crate can supply a prelude macro to every file in the target.
// Conditional imports remain possible unless the list rules out format.
fn imports_format(meta: &syn::Meta) -> bool {
    use syn::{punctuated::Punctuated, Meta, Token};
    let conditional = meta.path().is_ident("cfg_attr");
    if !conditional && !meta.path().is_ident("macro_use") {
        return false;
    }
    let Meta::List(list) = meta else {
        return true;
    };
    let Ok(items) = list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated) else {
        return true;
    };
    if conditional {
        return items.iter().skip(1).any(imports_format);
    }
    items.iter().any(|item| {
        item.path()
            .get_ident()
            .is_none_or(|name| name.unraw() == "format")
    })
}

pub(super) fn extern_crate(parsed: &mut super::Parsed, item: &syn::ItemExternCrate) {
    if item.attrs.iter().any(|attr| imports_format(&attr.meta)) {
        parsed.macro_defs.push("format".to_owned());
    }
    let library = item.ident.unraw().to_string();
    let path = ScopedPath {
        block: parsed.block,
        scope: parsed.scope.clone(),
        absolute: library != "self",
        import: None,
        use_line: None,
        macro_call: false,
        segments: vec![if library == "self" {
            "crate".to_owned()
        } else {
            library
        }],
    };
    if let Some((_, alias)) = &item.rename {
        if *alias != "_" {
            let visible = visibility(&item.vis);
            parsed.add_binding(alias.unraw().to_string(), &path, visible);
        }
    }
    parsed.paths.push(path);
}

pub(super) fn record_use(parsed: &mut super::Parsed, usage: &syn::ItemUse) {
    let visible = visibility(&usage.vis);
    for (segments, alias) in collect_use(&usage.tree) {
        let path = ScopedPath {
            block: parsed.block,
            scope: parsed.scope.clone(),
            segments,
            absolute: usage.leading_colon.is_some(),
            import: Some(true),
            use_line: Some(usage.use_token.span.start().line as u32),
            macro_call: false,
        };
        match alias {
            Alias::Name(name) => parsed.add_binding(name, &path, visible),
            Alias::Glob => parsed.add_glob(GlobUse {
                path: path.clone(),
                visible,
            }),
            Alias::Own(name) if parsed.block.is_none() => parsed.show_macro(&name, visible),
            Alias::Own(_) | Alias::Hidden => {}
        }
        parsed.paths.push(path);
    }
}

// An unknown glob takes precedence over standard imports in the same scope.
// Include tracking conservatively considers either kind of glob.
#[derive(Clone, Copy, Default, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Glob {
    #[default]
    None,
    Standard,
    Unknown,
}

pub(super) fn globs<'a>(items: impl Iterator<Item = &'a syn::Item>) -> Glob {
    items
        .filter_map(|item| match item {
            syn::Item::Use(usage) => Some(classify(&usage.tree, None)),
            _ => None,
        })
        .max()
        .unwrap_or_default()
}

fn classify(tree: &syn::UseTree, root: Option<&syn::Ident>) -> Glob {
    match tree {
        syn::UseTree::Glob(_) => match root.map(|ident| ident.unraw().to_string()).as_deref() {
            Some("std" | "core" | "alloc") => Glob::Standard,
            _ => Glob::Unknown,
        },
        syn::UseTree::Path(path) => classify(&path.tree, root.or(Some(&path.ident))),
        syn::UseTree::Group(group) => group
            .items
            .iter()
            .map(|item| classify(item, root))
            .max()
            .unwrap_or_default(),
        _ => Glob::None,
    }
}

pub(super) fn visit_block(parsed: &mut super::Parsed, block: &syn::Block) {
    let parent = parsed.block.replace(parsed.blocks.len());
    parsed.blocks.push(super::Block {
        parent,
        bindings: Vec::new(),
        type_names: Vec::new(),
        decls: Vec::new(),
        globs: Vec::new(),
    });
    let enclosing_glob = parsed.glob;
    let items = block.stmts.iter().filter_map(|stmt| match stmt {
        syn::Stmt::Item(item) => Some(item),
        _ => None,
    });
    parsed.glob = enclosing_glob.max(globs(items));
    parsed.with_locals(|p| syn::visit::visit_block(p, block));
    parsed.glob = enclosing_glob;
    parsed.block = parent;
}
