//! Explicit `use` imports that bring `serde_json::json` or `tokio::select`
//! into scope, kept per module and block. An unqualified or renamed call is the
//! known macro only when one import is visible and no `macro_rules!` of that
//! name is in scope; otherwise the binding is ambiguous and stays opaque.

use super::Known;
use syn::{Attribute, File, Item, ItemMod, Stmt, UseTree};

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
struct Scope {
    module: bool,
    imports: Vec<(String, Known)>,
    macros: Vec<String>,
}

#[derive(Default)]
pub(in crate::rust) struct MacroImports(Vec<Scope>);

impl MacroImports {
    pub(in crate::rust) fn for_file(file: &File) -> Self {
        let mut imports = Self::default();
        imports.push(true, &file.items);
        imports
    }

    pub(in crate::rust) fn push_module(&mut self, item: &ItemMod) {
        if let Some((_, items)) = &item.content {
            self.push(true, items);
        }
    }

    pub(in crate::rust) fn push_block(&mut self, stmts: &[Stmt]) {
        let items: Vec<&Item> = stmts
            .iter()
            .filter_map(|stmt| match stmt {
                Stmt::Item(item) => Some(item),
                _ => None,
            })
            .collect();
        self.push_refs(false, &items);
    }

    pub(in crate::rust) fn pop(&mut self) {
        self.0.pop();
    }

    fn push(&mut self, module: bool, items: &[Item]) {
        self.push_refs(module, &items.iter().collect::<Vec<_>>());
    }

    fn push_refs(&mut self, module: bool, items: &[&Item]) {
        let mut scope = Scope {
            module,
            ..Scope::default()
        };
        for item in items {
            scope.add(item);
        }
        self.0.push(scope);
    }

    pub(super) fn resolve(&self, name: &str) -> Resolution {
        let imported = |scope: &&Scope| scope.imports.iter().any(|(local, _)| local == name);
        // An import is visible in nested blocks but not in child modules.
        let mut visible = None;
        for scope in self.0.iter().rev() {
            if imported(&scope) {
                visible = Some(scope);
                break;
            }
            if scope.module {
                break;
            }
        }
        let Some(scope) = visible else {
            return Resolution::Unbound;
        };
        if self.0.iter().any(|s| s.macros.iter().any(|m| m == name)) {
            return Resolution::Ambiguous;
        }
        let mut kinds = scope
            .imports
            .iter()
            .filter(|(local, _)| local == name)
            .map(|(_, kind)| *kind);
        let first = kinds.next().expect("name was imported");
        if kinds.all(|kind| kind == first) {
            Resolution::Known(first)
        } else {
            Resolution::Ambiguous
        }
    }
}

impl Scope {
    fn add(&mut self, item: &Item) {
        match item {
            Item::Use(item) => self.walk(&item.tree, &mut Vec::new()),
            Item::Macro(item) if item.mac.path.is_ident("macro_rules") => {
                self.macros
                    .extend(item.ident.iter().map(ToString::to_string));
            }
            Item::Mod(item) if has_macro_use(&item.attrs) => {
                for inner in item.content.iter().flat_map(|(_, items)| items) {
                    if matches!(inner, Item::Macro(_) | Item::Mod(_)) {
                        self.add_macros_only(inner);
                    }
                }
            }
            _ => {}
        }
    }

    /// `#[macro_use]` leaks a child module's macros into this scope.
    fn add_macros_only(&mut self, item: &Item) {
        let mut leaked = Self::default();
        leaked.add(item);
        self.macros.append(&mut leaked.macros);
    }

    fn walk(&mut self, tree: &UseTree, prefix: &mut Vec<String>) {
        match tree {
            UseTree::Path(path) => {
                prefix.push(path.ident.to_string());
                self.walk(&path.tree, prefix);
                prefix.pop();
            }
            UseTree::Group(group) => {
                for item in &group.items {
                    self.walk(item, prefix);
                }
            }
            UseTree::Name(name) => self.leaf(prefix, &name.ident, &name.ident),
            UseTree::Rename(rename) => self.leaf(prefix, &rename.ident, &rename.rename),
            UseTree::Glob(_) => {}
        }
    }

    fn leaf(&mut self, prefix: &[String], name: &syn::Ident, local: &syn::Ident) {
        let kind = match (prefix, name.to_string().as_str()) {
            ([krate], "json") if krate == "serde_json" => Known::Json,
            ([krate], "select") if krate == "tokio" => Known::Select,
            _ => return,
        };
        self.imports.push((local.to_string(), kind));
    }
}

fn has_macro_use(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| attr.path().is_ident("macro_use"))
}
