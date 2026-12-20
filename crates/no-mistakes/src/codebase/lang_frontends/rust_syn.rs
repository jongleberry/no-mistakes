use super::super::declaration_lines::DeclarationRecords;
use super::rust_use;
use proc_macro2::{Ident, TokenStream, TokenTree};
use std::collections::BTreeSet;
use syn::visit::{self, Visit};
use syn::{Attribute, ExprMethodCall, Item, Macro, Path, UseTree, Visibility};

pub(super) struct RustSynFacts {
    pub declarations: DeclarationRecords,
    pub references: Vec<String>,
    pub path_modules: Vec<String>,
}

pub(super) fn extract_rust_syn(source: &str, module: Option<&str>) -> Option<RustSynFacts> {
    let file = syn::parse_file(source).ok()?;
    let mut declarations = DeclarationRecords::new();
    for item in &file.items {
        collect_item_declaration(item, &mut declarations);
    }
    let mut visitor = RefVisitor {
        module,
        references: BTreeSet::new(),
        path_modules: BTreeSet::new(),
    };
    visitor.visit_file(&file);
    Some(RustSynFacts {
        declarations,
        references: visitor.references.into_iter().collect(),
        path_modules: visitor.path_modules.into_iter().collect(),
    })
}

fn collect_item_declaration(item: &Item, out: &mut DeclarationRecords) {
    match item {
        Item::Fn(item) if is_public(&item.vis) => record(out, &item.sig.ident, "function"),
        Item::Struct(item) if is_public(&item.vis) => record(out, &item.ident, "struct"),
        Item::Enum(item) if is_public(&item.vis) => record(out, &item.ident, "enum"),
        Item::Trait(item) if is_public(&item.vis) => record(out, &item.ident, "interface"),
        Item::Type(item) if is_public(&item.vis) => record(out, &item.ident, "type"),
        Item::Const(item) if is_public(&item.vis) => record(out, &item.ident, "const"),
        Item::Static(item) if is_public(&item.vis) => record(out, &item.ident, "var"),
        Item::Mod(item) if is_public(&item.vis) => record(out, &item.ident, "module"),
        Item::Use(item) if is_public(&item.vis) => collect_use_exports(&item.tree, None, out),
        Item::Macro(item) if item.mac.path.is_ident("macro_rules") => {
            if let Some(ident) = &item.ident {
                record(out, ident, "macro");
            }
        }
        _ => {}
    }
}

fn is_public(vis: &Visibility) -> bool {
    !matches!(vis, Visibility::Inherited)
}

fn record(out: &mut DeclarationRecords, ident: &Ident, kind: &'static str) {
    let line = ident.span().start().line as u32;
    out.entry(ident.to_string())
        .and_modify(|(prev_line, prev_kind)| {
            if line < *prev_line {
                *prev_line = line;
                *prev_kind = kind;
            }
        })
        .or_insert((line, kind));
}

fn collect_use_exports(tree: &UseTree, parent: Option<&Ident>, out: &mut DeclarationRecords) {
    match tree {
        UseTree::Name(name) => {
            if name.ident == "self" {
                if let Some(parent) = parent {
                    record(out, parent, "re-export");
                }
            } else {
                record(out, &name.ident, "re-export");
            }
        }
        UseTree::Rename(rename) => record(out, &rename.rename, "re-export"),
        UseTree::Path(path) => collect_use_exports(&path.tree, Some(&path.ident), out),
        UseTree::Group(group) => {
            for item in &group.items {
                collect_use_exports(item, parent, out);
            }
        }
        UseTree::Glob(_) => {}
    }
}

struct RefVisitor<'a> {
    module: Option<&'a str>,
    references: BTreeSet<String>,
    path_modules: BTreeSet<String>,
}

impl RefVisitor<'_> {
    fn record_ident(&mut self, ident: &Ident) {
        let name = ident.to_string();
        if !is_rust_keyword_or_primitive(&name) {
            self.references.insert(name);
        }
    }

    fn record_token_idents(&mut self, tokens: TokenStream) {
        for tree in tokens {
            match tree {
                TokenTree::Ident(ident) => self.record_ident(&ident),
                TokenTree::Group(group) => self.record_token_idents(group.stream()),
                TokenTree::Punct(_) | TokenTree::Literal(_) => {}
            }
        }
    }

    fn record_path_modules(&mut self, path: &Path) {
        if path.segments.len() < 2 {
            return;
        }
        let segments: Vec<String> = path
            .segments
            .iter()
            .map(|seg| seg.ident.to_string())
            .collect();
        let (kind, rest) = match segments[0].as_str() {
            "crate" | "super" | "self" => (segments[0].as_str(), &segments[1..]),
            _ => ("self", &segments[..]),
        };
        if rest.is_empty() {
            return;
        }
        let joined = rest.join(".");
        let qualified = rust_use::qualify_rust_use(kind, &joined, self.module);
        for prefix in rust_use::rust_path_prefixes(&qualified) {
            self.path_modules.insert(prefix);
        }
    }
}

impl<'ast> Visit<'ast> for RefVisitor<'_> {
    fn visit_path(&mut self, node: &'ast Path) {
        self.record_path_modules(node);
        for segment in &node.segments {
            self.record_ident(&segment.ident);
            visit::visit_path_arguments(self, &segment.arguments);
        }
    }

    fn visit_use_tree(&mut self, node: &'ast UseTree) {
        match node {
            UseTree::Name(name) => self.record_ident(&name.ident),
            UseTree::Rename(rename) => self.record_ident(&rename.ident),
            UseTree::Path(path) => {
                self.record_ident(&path.ident);
                self.visit_use_tree(&path.tree);
            }
            UseTree::Group(group) => {
                for item in &group.items {
                    self.visit_use_tree(item);
                }
            }
            UseTree::Glob(_) => {}
        }
    }

    fn visit_expr_method_call(&mut self, node: &'ast ExprMethodCall) {
        self.record_ident(&node.method);
        visit::visit_expr_method_call(self, node);
    }

    fn visit_macro(&mut self, node: &'ast Macro) {
        if !node.path.is_ident("macro_rules") {
            self.visit_path(&node.path);
            self.record_token_idents(node.tokens.clone());
        }
    }

    fn visit_attribute(&mut self, node: &'ast Attribute) {
        if node.path().is_ident("doc") {
            return;
        }
        if let syn::Meta::List(list) = &node.meta {
            self.visit_path(&list.path);
            self.record_token_idents(list.tokens.clone());
        }
    }
}

pub(super) fn is_rust_keyword_or_primitive(ident: &str) -> bool {
    const IGNORED: &[&str] = &[
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
        "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move",
        "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait",
        "true", "type", "unsafe", "use", "where", "while", "try", "yield", "bool", "char", "str",
        "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize",
        "f32", "f64",
    ];
    IGNORED.contains(&ident)
}
