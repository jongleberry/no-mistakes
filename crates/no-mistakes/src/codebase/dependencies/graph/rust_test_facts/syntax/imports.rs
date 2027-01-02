mod embed_scope;
use super::names::visibility;
use super::{GlobUse, ScopedPath};
pub(super) use embed_scope::EmbedScope;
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

pub(super) fn extern_crate(parsed: &mut super::Parsed, item: &syn::ItemExternCrate) {
    for attr in &item.attrs {
        super::macros::formatting::record_imports(&attr.meta, &mut parsed.macro_defs);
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
        if usage.attrs.is_empty() && parsed.scope.is_empty() && parsed.block.is_none() {
            if let ([root, item], Alias::Name(name)) = (segments.as_slice(), &alias) {
                if root == "anyhow" && name == item {
                    parsed.origins.imports.push(name.clone());
                }
            }
        }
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

pub(super) fn globs<'a>(
    items: impl Iterator<Item = &'a syn::Item>,
    scope: &mut EmbedScope,
) -> Glob {
    items
        .filter_map(|item| match item {
            syn::Item::Use(usage) => Some(classify(&usage.tree, None, scope)),
            _ => None,
        })
        .max()
        .unwrap_or_default()
}

fn classify(tree: &syn::UseTree, root: Option<&syn::Ident>, scope: &mut EmbedScope) -> Glob {
    match tree {
        syn::UseTree::Glob(_) => match root.map(|ident| ident.unraw().to_string()).as_deref() {
            Some("std" | "core" | "alloc") => Glob::Standard,
            _ => Glob::Unknown,
        },
        syn::UseTree::Path(path) => classify(&path.tree, root.or(Some(&path.ident)), scope),
        syn::UseTree::Group(group) => group
            .items
            .iter()
            .map(|item| classify(item, root, scope))
            .max()
            .unwrap_or_default(),
        syn::UseTree::Name(name) => {
            scope.import(&name.ident, root);
            Glob::None
        }
        syn::UseTree::Rename(rename) => {
            scope.import(
                &rename.rename,
                root.filter(|_| rename.ident == rename.rename),
            );
            Glob::None
        }
    }
}

pub(super) fn visit_block(parsed: &mut super::Parsed, block: &syn::Block) {
    let parent = parsed.block.replace(parsed.blocks.len());
    // The brace span is the block span. Asking Spanned for it reprints every statement.
    let start = block.brace_token.span.join().start();
    parsed.blocks.push(super::Block {
        start: (start.line, start.column),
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
    let outer = parsed.embed_scope;
    parsed.glob = enclosing_glob.max(globs(items, &mut parsed.embed_scope));
    parsed.with_locals(|p| syn::visit::visit_block(p, block));
    parsed.glob = enclosing_glob;
    parsed.embed_scope = outer;
    parsed.block = parent;
}
