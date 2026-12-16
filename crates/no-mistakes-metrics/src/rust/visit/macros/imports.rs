//! Explicit `use` imports that bring `serde_json::json` or `tokio::select`
//! into scope, so an unqualified or renamed call is the known macro and a
//! same-name macro from anywhere else stays opaque.

use super::Known;
use syn::visit::{self, Visit};
use syn::{File, ItemUse, UseTree};

#[derive(Default)]
pub(in crate::rust) struct MacroImports(Vec<(String, Known)>);

impl MacroImports {
    pub(super) fn resolve(&self, name: &str) -> Option<Known> {
        self.0
            .iter()
            .find_map(|(local, kind)| (local == name).then_some(*kind))
    }
}

pub(in crate::rust) fn collect_macro_imports(file: &File) -> MacroImports {
    let mut collector = Collector::default();
    collector.visit_file(file);
    MacroImports(collector.imports)
}

#[derive(Default)]
struct Collector {
    imports: Vec<(String, Known)>,
}

impl Collector {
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

impl<'ast> Visit<'ast> for Collector {
    fn visit_item_use(&mut self, item: &'ast ItemUse) {
        self.walk(&item.tree, &mut Vec::new());
        visit::visit_item_use(self, item);
    }
}
