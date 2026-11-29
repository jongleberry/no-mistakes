use std::collections::{BTreeMap, BTreeSet};
use syn::{
    ext::IdentExt, visit::Visit, File, Ident, Item, ItemMod, ItemUse, PatIdent, Path, UseTree,
};

#[derive(Default)]
pub(super) struct Bindings {
    aliases: BTreeMap<String, Import>,
    names: BTreeMap<String, usize>,
    blocked: BTreeSet<String>,
    glob: bool,
}

enum Import {
    Namespace(bool),
    Function(String, bool),
}

impl Bindings {
    pub(super) fn collect(file: &File) -> Self {
        let mut bindings = Self::default();
        for item in &file.items {
            if let Item::Use(import) = item {
                walk(&import.tree, &mut Vec::new(), &mut |segments, local| {
                    let absolute = import.leading_colon.is_some();
                    let target = match segments {
                        [krate] if krate == "sqlx" => Import::Namespace(absolute),
                        [krate, name] if krate == "sqlx" => {
                            Import::Function(name.clone(), absolute)
                        }
                        _ => return,
                    };
                    bindings.aliases.insert(local.to_string(), target);
                });
            }
        }
        bindings.visit_file(file);
        bindings
    }

    pub(super) fn resolve(&self, path: &Path, module_root: bool) -> Option<String> {
        let mut segments = path.segments.iter();
        let first = segments.next()?.ident.unraw().to_string();
        let second = segments.next();
        if segments.next().is_some() {
            return None;
        }
        if path.leading_colon.is_some() {
            return (first == "sqlx")
                .then_some(second?)
                .map(|s| s.ident.unraw().to_string());
        }
        if !module_root || self.glob || self.blocked.contains(&first) {
            return None;
        }
        let count = self.names.get(&first).copied().unwrap_or_default();
        let external = !self.blocked.contains("sqlx") && !self.names.contains_key("sqlx");
        match (count, self.aliases.get(&first), second) {
            (0, _, Some(name)) if first == "sqlx" && external => {
                Some(name.ident.unraw().to_string())
            }
            (1, Some(Import::Namespace(absolute)), Some(name)) if *absolute || external => {
                Some(name.ident.unraw().to_string())
            }
            (1, Some(Import::Function(name, absolute)), None) if *absolute || external => {
                Some(name.clone())
            }
            _ => None,
        }
    }
}

impl<'ast> Visit<'ast> for Bindings {
    fn visit_item_use(&mut self, item: &'ast ItemUse) {
        self.glob |= walk(&item.tree, &mut Vec::new(), &mut |_, local| {
            *self.names.entry(local.to_string()).or_default() += 1;
        });
    }

    fn visit_item(&mut self, item: &'ast Item) {
        let ident = match item {
            Item::Const(item) => Some(&item.ident),
            Item::Enum(item) => Some(&item.ident),
            Item::ExternCrate(item) => {
                Some(item.rename.as_ref().map_or(&item.ident, |(_, name)| name))
            }
            Item::Fn(item) => Some(&item.sig.ident),
            Item::Macro(item) => item.ident.as_ref(),
            Item::Static(item) => Some(&item.ident),
            Item::Struct(item) => Some(&item.ident),
            Item::Trait(item) => Some(&item.ident),
            Item::TraitAlias(item) => Some(&item.ident),
            Item::Type(item) => Some(&item.ident),
            Item::Union(item) => Some(&item.ident),
            _ => None,
        };
        if let Some(ident) = ident {
            self.blocked.insert(ident.unraw().to_string());
        }
        syn::visit::visit_item(self, item);
    }

    fn visit_item_mod(&mut self, module: &'ast ItemMod) {
        self.blocked.insert(module.ident.unraw().to_string());
    }

    fn visit_pat_ident(&mut self, pattern: &'ast PatIdent) {
        self.blocked.insert(pattern.ident.unraw().to_string());
        syn::visit::visit_pat_ident(self, pattern);
    }
}

fn walk(
    tree: &UseTree,
    prefix: &mut Vec<String>,
    record: &mut impl FnMut(&[String], &str),
) -> bool {
    match tree {
        UseTree::Path(path) => {
            prefix.push(path.ident.unraw().to_string());
            let glob = walk(&path.tree, prefix, record);
            prefix.pop();
            glob
        }
        UseTree::Name(name) => {
            leaf(prefix, &name.ident, &name.ident, record);
            false
        }
        UseTree::Rename(rename) => {
            leaf(prefix, &rename.ident, &rename.rename, record);
            false
        }
        UseTree::Group(group) => {
            let mut glob = false;
            for entry in &group.items {
                glob |= walk(entry, prefix, record);
            }
            glob
        }
        UseTree::Glob(_) => true,
    }
}

fn leaf(
    prefix: &mut Vec<String>,
    name: &Ident,
    local: &Ident,
    record: &mut impl FnMut(&[String], &str),
) {
    if name == "self" {
        if local == "self" {
            if let Some(name) = prefix.last() {
                record(prefix, name);
            }
        } else {
            record(prefix, &local.unraw().to_string());
        }
    } else {
        prefix.push(name.unraw().to_string());
        record(prefix, &local.unraw().to_string());
        prefix.pop();
    }
}
