//! Reads the macros a `#[macro_use]` module leaks into its parent, including
//! modules declared as `mod name;` whose body lives in another file.

use std::path::{Path, PathBuf};
use syn::{Attribute, Item, ItemMod};

/// Deepest chain of `#[macro_use] mod` files followed before giving up.
const MAX_DEPTH: u8 = 16;

pub(super) fn has_macro_use(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| attr.path().is_ident("macro_use"))
}

fn has_path_attr(item: &ItemMod) -> bool {
    item.attrs.iter().any(|attr| attr.path().is_ident("path"))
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
pub(super) fn leaked_from_mod(item: &ItemMod, dirs: &[PathBuf], depth: u8) -> Vec<Option<String>> {
    let name = item.ident.to_string();
    // A `#[path]` module is not read, inline or not: its directory is unknown.
    if has_path_attr(item) {
        return vec![None];
    }
    if let Some((_, items)) = &item.content {
        return leaked(items, &join(dirs, &name), depth);
    }
    match read_module(item, dirs) {
        Some((items, own_dir)) if depth < MAX_DEPTH => leaked(&items, &[own_dir], depth + 1),
        _ => vec![None],
    }
}

fn leaked(items: &[Item], dirs: &[PathBuf], depth: u8) -> Vec<Option<String>> {
    let mut names = Vec::new();
    for item in items {
        match item {
            Item::Macro(item) if item.mac.path.is_ident("macro_rules") => {
                names.extend(item.ident.iter().map(|name| Some(name.to_string())));
            }
            Item::Mod(item) if has_macro_use(&item.attrs) => {
                names.extend(leaked_from_mod(item, dirs, depth));
            }
            _ => {}
        }
    }
    names
}

/// The parsed items and child directory of `mod name;`, when exactly one of
/// `name.rs` or `name/mod.rs` exists and parses.
fn read_module(item: &ItemMod, dirs: &[PathBuf]) -> Option<(Vec<Item>, PathBuf)> {
    let name = item.ident.to_string();
    let mut found = dirs.iter().flat_map(|dir| {
        [
            dir.join(format!("{name}.rs")),
            dir.join(&name).join("mod.rs"),
        ]
        .into_iter()
        .filter(|file| file.is_file())
        .map(|file| (file, dir.join(&name)))
        .collect::<Vec<_>>()
    });
    let (file, own_dir) = found.next()?;
    if found.next().is_some() {
        return None;
    }
    let source = std::fs::read_to_string(file).ok()?;
    Some((syn::parse_file(&source).ok()?.items, own_dir))
}
