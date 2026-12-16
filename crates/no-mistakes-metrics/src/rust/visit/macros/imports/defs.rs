//! Names an in-file module tree defines, to tell a `use` of a function, type or
//! module from a `use` of a macro.

use std::collections::{HashMap, HashSet};
use syn::{Item, ItemMacro, UseTree};

#[derive(Default)]
struct ModuleDefs {
    /// Functions, types, constants and modules: the non-macro namespaces.
    values: HashSet<String>,
    macros: HashSet<String>,
    /// Inline child modules, which a path can walk through.
    modules: HashSet<String>,
    /// A re-exported name could be a macro of the same name as a function.
    reexports: HashSet<String>,
    /// An item-position macro call, a glob re-export or a `cfg` duplicate of
    /// this module could define any name here.
    opaque: bool,
}

#[derive(Default)]
pub(super) struct Defs(HashMap<Vec<String>, ModuleDefs>);

impl Defs {
    pub(super) fn build(items: &[Item]) -> Self {
        let mut defs = Self::default();
        defs.index(&mut Vec::new(), items);
        defs
    }

    fn index(&mut self, path: &mut Vec<String>, items: &[Item]) {
        let mut module = ModuleDefs::default();
        let mut children = Vec::new();
        for item in items {
            match item {
                Item::Fn(i) => insert(&mut module.values, &i.sig.ident),
                Item::Struct(i) => insert(&mut module.values, &i.ident),
                Item::Enum(i) => insert(&mut module.values, &i.ident),
                Item::Union(i) => insert(&mut module.values, &i.ident),
                Item::Trait(i) => insert(&mut module.values, &i.ident),
                Item::Type(i) => insert(&mut module.values, &i.ident),
                Item::Const(i) => insert(&mut module.values, &i.ident),
                Item::Static(i) => insert(&mut module.values, &i.ident),
                Item::Mod(i) => {
                    insert(&mut module.values, &i.ident);
                    if let Some((_, inner)) = &i.content {
                        insert(&mut module.modules, &i.ident);
                        children.push((i.ident.to_string(), inner));
                    }
                }
                Item::Use(i) => record_use(&mut module, &i.tree),
                Item::Macro(i) => record_macro(&mut module, i),
                Item::Verbatim(_) => module.opaque = true,
                _ => {}
            }
        }
        // The same module declared twice (`#[cfg]` alternatives) is unknown.
        if let Some(earlier) = self.0.get_mut(path.as_slice()) {
            earlier.opaque = true;
        } else {
            self.0.insert(path.clone(), module);
        }
        for (name, inner) in children {
            path.push(name);
            self.index(path, inner);
            path.pop();
        }
    }

    /// True when `prefix::leaf`, used from inline module `from`, names a
    /// function, type or module of this file and no macro of that name.
    pub(super) fn is_non_macro(&self, from: &[String], prefix: &[String], leaf: &str) -> bool {
        let Some(target) = self.target(from, prefix) else {
            return false;
        };
        self.0.get(&target).is_some_and(|module| {
            !module.opaque
                && module.values.contains(leaf)
                && !module.macros.contains(leaf)
                && !module.reexports.contains(leaf)
        })
    }

    fn target(&self, from: &[String], prefix: &[String]) -> Option<Vec<String>> {
        let (first, rest) = prefix.split_first()?;
        let mut current = match first.as_str() {
            "self" => from.to_vec(),
            "super" => parent(from)?,
            name if self.0.get(from)?.modules.contains(name) => {
                let mut path = from.to_vec();
                path.push(name.to_owned());
                path
            }
            _ => return None,
        };
        for segment in rest {
            if segment == "super" {
                current = parent(&current)?;
                continue;
            }
            current.push(segment.clone());
            self.0.get(&current)?;
        }
        Some(current)
    }
}

fn parent(path: &[String]) -> Option<Vec<String>> {
    let (_, rest) = path.split_last()?;
    Some(rest.to_vec())
}

fn insert(set: &mut HashSet<String>, ident: &syn::Ident) {
    set.insert(ident.to_string());
}

fn record_use(module: &mut ModuleDefs, tree: &UseTree) {
    match tree {
        UseTree::Path(path) => record_use(module, &path.tree),
        UseTree::Group(group) => group.items.iter().for_each(|item| record_use(module, item)),
        UseTree::Name(name) => insert(&mut module.reexports, &name.ident),
        UseTree::Rename(rename) => insert(&mut module.reexports, &rename.rename),
        UseTree::Glob(_) => module.opaque = true,
    }
}

fn record_macro(module: &mut ModuleDefs, item: &ItemMacro) {
    match (&item.ident, item.mac.path.is_ident("macro_rules")) {
        (Some(name), true) => insert(&mut module.macros, name),
        _ => module.opaque = true,
    }
}
