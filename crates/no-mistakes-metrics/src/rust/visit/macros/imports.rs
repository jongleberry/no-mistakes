//! Explicit `use` imports that bring `serde_json::json` or `tokio::select`
//! into scope, kept per module and block. An unqualified or renamed call is the
//! known macro only when one import is visible and no `macro_rules!` of that
//! name was declared before the call; otherwise the binding is ambiguous and
//! stays opaque.
//!
//! Macros and values live in separate namespaces: an import that provably
//! names a non-macro item of this file (a function, type or module) never
//! shadows a macro. An import whose target cannot be seen stays ambiguous.

mod defs;
mod files;
mod scope;

use super::Known;
use defs::Defs;
pub(in crate::rust) use files::ModuleReader;
use scope::{Binding, Scope};
use std::path::PathBuf;
use syn::{File, Item, ItemMod, Stmt};

/// A source position as `(line, column)`, ordered textually.
pub(super) type Pos = (usize, usize);

/// What an unqualified macro name means at one call site.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Resolution {
    Known(Known),
    /// Not an imported name: handled as an ordinary macro.
    Unbound,
    /// Shadowed by a `macro_rules!` or imported two ways: unanalyzable.
    Ambiguous,
}

#[derive(Default)]
pub(in crate::rust) struct MacroImports<'a> {
    scopes: Vec<Scope>,
    defs: Defs,
    read: Option<ModuleReader<'a>>,
}

impl<'a> MacroImports<'a> {
    /// `modules` is the file's path and the reader for `#[macro_use] mod name;`
    /// files; without it every such module is unreadable.
    pub(in crate::rust) fn for_file(
        file: &File,
        modules: Option<(&std::path::Path, ModuleReader<'a>)>,
    ) -> Self {
        let mut imports = Self {
            scopes: Vec::new(),
            defs: Defs::build(&file.items),
            read: modules.map(|(_, read)| read),
        };
        let dirs = modules
            .map(|(path, _)| files::root_dirs(path))
            .unwrap_or_default();
        let items: Vec<&Item> = file.items.iter().collect();
        imports.push_refs(true, Vec::new(), dirs, &items);
        imports
    }

    pub(in crate::rust) fn push_module(&mut self, item: &ItemMod) {
        let Some((_, items)) = &item.content else {
            return;
        };
        let parent = self.scopes.last();
        let name = item.ident.to_string();
        let mut path = parent.map(|scope| scope.path.clone()).unwrap_or_default();
        path.push(name.clone());
        let dirs = parent.map_or_else(Vec::new, |scope| files::join(&scope.dirs, &name));
        let items: Vec<&Item> = items.iter().collect();
        self.push_refs(true, path, dirs, &items);
    }

    pub(in crate::rust) fn push_block(&mut self, stmts: &[Stmt]) {
        let items: Vec<&Item> = stmts
            .iter()
            .filter_map(|stmt| match stmt {
                Stmt::Item(item) => Some(item),
                _ => None,
            })
            .collect();
        let parent = self.scopes.last();
        let path = parent.map(|scope| scope.path.clone()).unwrap_or_default();
        let dirs: Vec<PathBuf> = parent.map(|scope| scope.dirs.clone()).unwrap_or_default();
        self.push_refs(false, path, dirs, &items);
    }

    pub(in crate::rust) fn pop(&mut self) {
        self.scopes.pop();
    }

    fn push_refs(&mut self, module: bool, path: Vec<String>, dirs: Vec<PathBuf>, items: &[&Item]) {
        let read = self.read.unwrap_or(&files::no_reader);
        let scope = Scope::build(module, path, dirs, items, &self.defs, read);
        self.scopes.push(scope);
    }

    pub(super) fn resolve(&self, name: &str, at: Pos) -> Resolution {
        // An import is visible in nested blocks but not in child modules.
        let mut visible: Vec<Vec<Option<Known>>> = Vec::new();
        for scope in self.scopes.iter().rev() {
            let kinds: Vec<_> = scope
                .imports
                .iter()
                .filter(|(local, _)| local == name)
                .filter_map(|(_, binding)| match binding {
                    Binding::Known(kind) => Some(Some(*kind)),
                    Binding::Unknown => Some(None),
                    Binding::NonMacro => None,
                })
                .collect();
            if !kinds.is_empty() {
                visible.push(kinds);
            }
            if scope.module {
                break;
            }
        }
        // Without a recognized import the name is an ordinary macro.
        if !visible.iter().flatten().any(Option::is_some) {
            return Resolution::Unbound;
        }
        // `macro_rules!` is textually scoped: only earlier declarations shadow.
        let shadowed = self.scopes.iter().any(|scope| {
            scope
                .shadows
                .iter()
                .any(|shadow| shadow.after < at && shadow.name.as_deref().is_none_or(|n| n == name))
        });
        if shadowed {
            return Resolution::Ambiguous;
        }
        // The innermost import wins; an unrecognized one over a recognized
        // import, or two different ones, cannot be resolved.
        let innermost = &visible[0];
        match innermost[0] {
            Some(first) if innermost.iter().all(|kind| *kind == Some(first)) => {
                Resolution::Known(first)
            }
            _ => Resolution::Ambiguous,
        }
    }
}
