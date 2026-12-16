use super::defs::Defs;
use super::files::ModuleReader;
use super::{files, Pos};
use crate::rust::visit::macros::Known;
use proc_macro2::LineColumn;
use std::path::PathBuf;
use syn::spanned::Spanned;
use syn::{Item, UseTree};

/// What an imported name is known to be.
pub(super) enum Binding {
    Known(Known),
    /// Could be a macro: its target is not visible in this file.
    Unknown,
    /// Provably a function, type or module of this file, never a macro.
    NonMacro,
}

/// A `macro_rules!` that shadows later calls; `name: None` is a module whose
/// macros could not be read, which may shadow any name.
pub(super) struct Shadow {
    pub(super) name: Option<String>,
    pub(super) after: Pos,
}

pub(super) struct Scope {
    pub(super) module: bool,
    /// Inline module path from the file root, to resolve `self`/`super`/`crate`.
    pub(super) path: Vec<String>,
    /// Directories that hold this scope's `mod name;` files.
    pub(super) dirs: Vec<PathBuf>,
    pub(super) imports: Vec<(String, Binding)>,
    pub(super) shadows: Vec<Shadow>,
}

pub(super) fn pos(at: LineColumn) -> Pos {
    (at.line, at.column)
}

impl Scope {
    pub(super) fn build(
        module: bool,
        path: Vec<String>,
        dirs: Vec<PathBuf>,
        items: &[&Item],
        defs: &Defs,
        read: ModuleReader<'_>,
    ) -> Self {
        let mut scope = Self {
            module,
            path,
            dirs,
            imports: Vec::new(),
            shadows: Vec::new(),
        };
        for item in items {
            scope.add(item, defs, read);
        }
        scope
    }

    fn add(&mut self, item: &Item, defs: &Defs, read: ModuleReader<'_>) {
        match item {
            Item::Use(item) => self.walk(&item.tree, &mut Vec::new(), defs),
            Item::Macro(item) if item.mac.path.is_ident("macro_rules") => {
                let after = pos(item.span().end());
                self.shadows.extend(item.ident.iter().map(|name| Shadow {
                    name: Some(name.to_string()),
                    after,
                }));
            }
            // `#[macro_use]` leaks a child module's macros after the module.
            Item::Mod(item) if files::has_macro_use(&item.attrs) => {
                let after = pos(item.span().end());
                let leaked = files::leaked_from_mod(item, &self.dirs, 0, read);
                self.shadows
                    .extend(leaked.into_iter().map(|name| Shadow { name, after }));
            }
            _ => {}
        }
    }

    fn walk(&mut self, tree: &UseTree, prefix: &mut Vec<String>, defs: &Defs) {
        match tree {
            UseTree::Path(path) => {
                prefix.push(path.ident.to_string());
                self.walk(&path.tree, prefix, defs);
                prefix.pop();
            }
            UseTree::Group(group) => {
                for item in &group.items {
                    self.walk(item, prefix, defs);
                }
            }
            UseTree::Name(name) => self.leaf(prefix, &name.ident, &name.ident, defs),
            UseTree::Rename(rename) => self.leaf(prefix, &rename.ident, &rename.rename, defs),
            UseTree::Glob(_) => {}
        }
    }

    fn leaf(&mut self, prefix: &[String], name: &syn::Ident, local: &syn::Ident, defs: &Defs) {
        let name = name.to_string();
        let binding = match (prefix, name.as_str()) {
            ([krate], "json") if krate == "serde_json" => Binding::Known(Known::Json),
            ([krate], "select") if krate == "tokio" => Binding::Known(Known::Select),
            _ if defs.is_non_macro(&self.path, prefix, &name) => Binding::NonMacro,
            _ => Binding::Unknown,
        };
        self.imports.push((local.to_string(), binding));
    }
}
