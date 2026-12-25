use std::collections::{BTreeSet, HashMap, HashSet};
use syn::visit::{self, Visit};
use syn::{ItemFn, ItemUse, UseTree};

/// What the short names in a file stand for.
#[derive(Default)]
pub(super) struct FileNames {
    imports: HashMap<String, BTreeSet<Vec<String>>>,
    functions: HashSet<String>,
}

impl FileNames {
    pub(super) fn collect(file: &syn::File) -> Self {
        let mut names = Self::default();
        names.visit_file(file);
        names
    }

    pub(super) fn declares_fn(&self, name: &str) -> bool {
        self.functions.contains(name)
    }

    /// The written path with its first name replaced by what `use` imports. A
    /// name that the file imports from two places stays as it is written.
    pub(super) fn resolve(&self, written: &[String]) -> Vec<String> {
        let origins = written.first().and_then(|first| self.imports.get(first));
        match origins.and_then(|origins| origins.iter().next()) {
            Some(origin) if origins.is_some_and(|origins| origins.len() == 1) => {
                origin.iter().chain(&written[1..]).cloned().collect()
            }
            _ => written.to_vec(),
        }
    }

    fn add(&mut self, tree: &UseTree, path: &[String]) {
        let (name, item) = match tree {
            UseTree::Path(part) => {
                let mut path = path.to_vec();
                path.push(part.ident.to_string());
                return self.add(&part.tree, &path);
            }
            UseTree::Group(group) => {
                return group.items.iter().for_each(|tree| self.add(tree, path));
            }
            UseTree::Glob(_) => return,
            UseTree::Name(name) => (name.ident.to_string(), name.ident.to_string()),
            UseTree::Rename(rename) => (rename.rename.to_string(), rename.ident.to_string()),
        };
        let mut origin = path.to_vec();
        let name = if item != "self" {
            origin.push(item);
            name
        } else if name == "self" {
            path.last().cloned().unwrap_or(name)
        } else {
            name
        };
        self.imports.entry(name).or_default().insert(origin);
    }
}

impl<'ast> Visit<'ast> for FileNames {
    fn visit_item_use(&mut self, item: &'ast ItemUse) {
        self.add(&item.tree, &[]);
    }

    fn visit_item_fn(&mut self, item: &'ast ItemFn) {
        self.functions.insert(item.sig.ident.to_string());
        visit::visit_item_fn(self, item);
    }
}
