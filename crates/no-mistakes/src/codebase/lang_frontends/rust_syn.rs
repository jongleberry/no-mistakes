use super::super::declaration_lines::DeclarationRecords;
use proc_macro2::Ident;
use syn::{ImplItem, Item, Path, UseTree, Visibility};

#[path = "rust_syn_refs.rs"]
mod refs;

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
    let (references, path_modules) = refs::collect_references(&file, module);
    Some(RustSynFacts {
        declarations,
        references,
        path_modules,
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
        Item::Mod(item) => {
            if is_public(&item.vis) {
                record(out, &item.ident, "module");
            }
            if let Some((_, items)) = &item.content {
                for nested in items {
                    collect_item_declaration(nested, out);
                }
            }
        }
        Item::Impl(item) if item.trait_.is_none() => {
            for impl_item in &item.items {
                match impl_item {
                    ImplItem::Fn(func) if is_public(&func.vis) => {
                        record(out, &func.sig.ident, "function");
                    }
                    ImplItem::Const(item) if is_public(&item.vis) => {
                        record(out, &item.ident, "const");
                    }
                    ImplItem::Type(item) if is_public(&item.vis) => {
                        record(out, &item.ident, "type");
                    }
                    _ => {}
                }
            }
        }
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

pub(super) fn is_format_macro(path: &Path) -> bool {
    const FORMAT_MACROS: &[&str] = &[
        "format",
        "format_args",
        "print",
        "println",
        "eprint",
        "eprintln",
        "write",
        "writeln",
        "panic",
        "todo",
        "unimplemented",
        "unreachable",
        "assert",
        "assert_eq",
        "assert_ne",
        "debug_assert",
        "debug_assert_eq",
        "debug_assert_ne",
    ];
    path.segments
        .last()
        .is_some_and(|seg| FORMAT_MACROS.contains(&seg.ident.to_string().as_str()))
}
