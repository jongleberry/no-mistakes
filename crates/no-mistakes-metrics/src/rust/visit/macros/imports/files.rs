//! Reads the macros a `#[macro_use]` module leaks into its parent, including
//! modules declared as `mod name;` whose body lives in another file.
//!
//! Module files are read only through the caller's reader (the request's
//! source store); without one, a file module is unreadable and unknown.

use proc_macro2::{TokenStream, TokenTree};
use std::path::{Path, PathBuf};
use syn::{Attribute, Item, ItemMod};

/// Reads one source file as text; `None` when it is missing or unreadable.
pub(in crate::rust) type ModuleReader<'a> = &'a dyn Fn(&Path) -> Option<String>;

/// Deepest chain of `#[macro_use] mod` files followed before giving up.
const MAX_DEPTH: u8 = 16;

pub(super) fn no_reader(_: &Path) -> Option<String> {
    None
}

/// A bare `#[macro_use]`, or a `#[cfg_attr(..., macro_use)]` that may add one.
pub(super) fn has_macro_use(attrs: &[Attribute]) -> bool {
    attrs
        .iter()
        .any(|attr| attr.path().is_ident("macro_use") || conditional(attr, "macro_use"))
}

/// A `#[path]`, or a `#[cfg_attr(..., path = ...)]` that may set one, makes the
/// module's location unknown. A `#[cfg_attr(..., macro_use)]` makes its macros
/// unknown: whether they leak depends on a configuration this file cannot see.
fn is_unknown(item: &ItemMod) -> bool {
    item.attrs.iter().any(|attr| {
        attr.path().is_ident("path") || conditional(attr, "path") || conditional(attr, "macro_use")
    })
}

/// A `cfg_attr` that mentions `name` anywhere, or whose list cannot be read.
fn conditional(attr: &Attribute, name: &str) -> bool {
    attr.path().is_ident("cfg_attr")
        && attr
            .meta
            .require_list()
            .map_or(true, |list| mentions(list.tokens.clone(), name))
}

fn mentions(tokens: TokenStream, name: &str) -> bool {
    tokens.into_iter().any(|token| match token {
        TokenTree::Ident(ident) => ident == name,
        TokenTree::Group(group) => mentions(group.stream(), name),
        _ => false,
    })
}

/// Directories that may hold the `mod name;` files of the file at `path`. A
/// `lib.rs`, `main.rs` or `mod.rs` owns its own directory; any other file may
/// be a crate root (sibling files) or a module file (its same-named directory).
pub(super) fn root_dirs(path: &Path) -> Vec<PathBuf> {
    let Some(parent) = path.parent() else {
        return Vec::new();
    };
    let owns_dir = matches!(
        path.file_name().and_then(|name| name.to_str()),
        Some("lib.rs" | "main.rs" | "mod.rs")
    );
    match path.file_stem() {
        Some(stem) if !owns_dir => vec![parent.join(stem), parent.to_path_buf()],
        _ => vec![parent.to_path_buf()],
    }
}

pub(super) fn join(dirs: &[PathBuf], name: &str) -> Vec<PathBuf> {
    dirs.iter().map(|dir| dir.join(name)).collect()
}

/// Names of the `macro_rules!` a `#[macro_use]` module leaks. `None` stands
/// for macros that could not be read, which may shadow any name.
pub(super) fn leaked_from_mod(
    item: &ItemMod,
    dirs: &[PathBuf],
    depth: u8,
    read: ModuleReader<'_>,
) -> Vec<Option<String>> {
    let name = item.ident.to_string();
    // A relocated module is not read, inline or not: its directory is unknown.
    if is_unknown(item) {
        return vec![None];
    }
    if let Some((_, items)) = &item.content {
        return leaked(items, &join(dirs, &name), depth, read);
    }
    match read_module(item, dirs, read) {
        Some((items, own_dir)) if depth < MAX_DEPTH => leaked(&items, &[own_dir], depth + 1, read),
        _ => vec![None],
    }
}

fn leaked(
    items: &[Item],
    dirs: &[PathBuf],
    depth: u8,
    read: ModuleReader<'_>,
) -> Vec<Option<String>> {
    let mut names = Vec::new();
    for item in items {
        match item {
            Item::Macro(item) if item.mac.path.is_ident("macro_rules") => {
                names.extend(item.ident.iter().map(|name| Some(name.to_string())));
            }
            // An item-position macro call may expand to any `macro_rules!`.
            Item::Macro(_) | Item::Verbatim(_) => names.push(None),
            Item::Mod(item) if has_macro_use(&item.attrs) => {
                names.extend(leaked_from_mod(item, dirs, depth, read));
            }
            _ => {}
        }
    }
    names
}

/// The parsed items and child directory of `mod name;`, when exactly one of
/// `name.rs` or `name/mod.rs` can be read and parses.
fn read_module(
    item: &ItemMod,
    dirs: &[PathBuf],
    read: ModuleReader<'_>,
) -> Option<(Vec<Item>, PathBuf)> {
    let name = item.ident.to_string();
    let mut found = dirs.iter().flat_map(|dir| {
        [
            dir.join(format!("{name}.rs")),
            dir.join(&name).join("mod.rs"),
        ]
        .into_iter()
        .filter_map(|file| read(&file).map(|source| (source, dir.join(&name))))
        .collect::<Vec<_>>()
    });
    let (source, own_dir) = found.next()?;
    if found.next().is_some() {
        return None;
    }
    Some((syn::parse_file(&source).ok()?.items, own_dir))
}
