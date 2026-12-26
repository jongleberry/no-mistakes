use super::super::declaration_lines::{DeclarationRecords, ReExportAlias};
use super::super::facts::RustMembers;
use crate::fx::FxHashSet;
use syn::{ImplItem, Item, Path, Visibility};

#[path = "rust_syn_members.rs"]
mod impls;
#[path = "rust_syn_refs.rs"]
mod refs;
#[path = "rust_syn_use.rs"]
mod use_exports;
use use_exports::{collect_use_exports, record_ident as record};

pub(super) struct RustSynFacts {
    pub declarations: DeclarationRecords,
    pub re_exports: Vec<ReExportAlias>,
    pub capture_lines: std::collections::BTreeMap<String, u32>,
    pub references: Vec<String>,
    pub path_modules: Vec<String>,
    pub paths: FxHashSet<String>,
    pub type_paths: FxHashSet<String>,
    pub members: RustMembers,
}

pub(super) fn extract_rust_syn(
    file: &syn::File,
    module: Option<&str>,
    collect_local_names: bool,
) -> RustSynFacts {
    let mut declarations = DeclarationRecords::new();
    let mut re_exports = Vec::new();
    let mut impl_members = Vec::new();
    for item in &file.items {
        collect_item_declaration(
            item,
            module,
            &mut declarations,
            &mut re_exports,
            &mut impl_members,
        );
    }
    impl_members.sort_unstable();
    impl_members.dedup();
    let mut capture_lines = Default::default();
    let mut members = RustMembers {
        impl_members,
        exports_complete: file.attrs.is_empty() && file.items.iter().all(exports_indexed),
        ..Default::default()
    };
    let (references, path_modules, paths, type_paths) = refs::collect_references(
        file,
        module,
        &mut capture_lines,
        &mut members,
        collect_local_names,
    );
    RustSynFacts {
        members,
        declarations,
        re_exports,
        capture_lines,
        references,
        path_modules,
        paths,
        type_paths,
    }
}

/// Every module that a dotted path runs through.
fn path_modules(paths: &crate::fx::FxHashSet<String>, module: Option<&str>) -> Vec<String> {
    let mut modules = std::collections::BTreeSet::new();
    for path in paths {
        let (kind, rest) = match path.split_once('.') {
            Some((kind @ ("crate" | "super" | "self"), rest)) => (kind, rest),
            _ => ("self", path.as_str()),
        };
        let qualified = super::rust_use::qualify_rust_use(kind, rest, module);
        modules.extend(super::rust_use::rust_path_prefixes(&qualified));
    }
    modules.into_iter().collect()
}

fn collect_item_declaration(
    item: &Item,
    module: Option<&str>,
    out: &mut DeclarationRecords,
    re_exports: &mut Vec<ReExportAlias>,
    impl_members: &mut Vec<(String, String)>,
) {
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
                let nested_mod = match module {
                    Some(m) => format!("{m}.{}", item.ident),
                    None => item.ident.to_string(),
                };
                for nested in items {
                    collect_item_declaration(
                        nested,
                        Some(&nested_mod),
                        out,
                        re_exports,
                        impl_members,
                    );
                }
            }
        }
        Item::Impl(item) if item.trait_.is_none() => {
            collect_impl_declarations(&item.items, out);
            impls::collect_impl(item, impl_members);
        }
        Item::Use(item) if is_public(&item.vis) => {
            let mut prefix = Vec::new();
            collect_use_exports(
                &item.tree,
                &mut prefix,
                module,
                item.leading_colon.is_some(),
                out,
                re_exports,
            );
        }
        Item::Macro(item) if item.mac.path.is_ident("macro_rules") => {
            if let Some(ident) = &item.ident {
                record(out, ident, "macro");
            }
        }
        _ => {}
    }
}

fn collect_impl_declarations(items: &[ImplItem], out: &mut DeclarationRecords) {
    for impl_item in items {
        match impl_item {
            ImplItem::Fn(func) if is_public(&func.vis) => record(out, &func.sig.ident, "function"),
            ImplItem::Const(item) if is_public(&item.vis) => record(out, &item.ident, "const"),
            ImplItem::Type(item) if is_public(&item.vis) => record(out, &item.ident, "type"),
            _ => {}
        }
    }
}

fn is_public(vis: &Visibility) -> bool {
    !matches!(vis, Visibility::Inherited)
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

pub(super) fn template_index(path: &Path) -> Option<usize> {
    match path.segments.last()?.ident.to_string().as_str() {
        "write" | "writeln" | "assert" | "debug_assert" => Some(1),
        "assert_eq" | "assert_ne" | "debug_assert_eq" | "debug_assert_ne" => Some(2),
        "format" | "format_args" | "print" | "println" | "eprint" | "eprintln" | "panic"
        | "todo" | "unimplemented" | "unreachable" => Some(0),
        _ => None,
    }
}

// Only reject unknown names for syntax covered by collect_item_declaration.
// Attributes and item macros may generate additional exports.
fn exports_indexed(item: &Item) -> bool {
    match item {
        Item::Fn(i) => i.attrs.is_empty(),
        Item::Struct(i) => i.attrs.is_empty(),
        Item::Enum(i) => i.attrs.is_empty(),
        Item::Trait(i) => i.attrs.is_empty(),
        Item::Type(i) => i.attrs.is_empty(),
        Item::Const(i) => i.attrs.is_empty(),
        Item::Static(i) => i.attrs.is_empty(),
        Item::Impl(i) => {
            i.trait_.is_none() && i.attrs.is_empty() && i.items.iter().all(impls::impl_indexed)
        }
        Item::Mod(i) => {
            i.attrs.is_empty()
                && i.content
                    .as_ref()
                    .is_none_or(|(_, items)| items.iter().all(exports_indexed))
        }
        _ => false,
    }
}
