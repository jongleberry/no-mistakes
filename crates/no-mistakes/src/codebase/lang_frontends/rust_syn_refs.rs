#[path = "rust_syn_format.rs"]
mod format_captures;
#[path = "rust_syn_opaque.rs"]
mod opaque;
#[path = "rust_syn_tokens.rs"]
mod tokens;
#[path = "rust_syn_type_words.rs"]
mod type_words;
use super::{path_modules, template_index, RustMembers};
use crate::fx::FxHashSet;
use opaque::record_new;
use proc_macro2::Ident;
use std::collections::BTreeMap;
use syn::visit::{self, Visit};
use syn::{Attribute, ExprMethodCall, ExprPath, File, ItemImpl, ItemType, Macro, Path, UseTree};
use type_words::TypeWords;

type ReferenceSet = FxHashSet<String>;

pub(super) fn collect_references(
    file: &File,
    module: Option<&str>,
    capture_lines: &mut BTreeMap<String, u32>,
    members: &mut RustMembers,
    collect_local_names: bool,
) -> (Vec<String>, Vec<String>, ReferenceSet, ReferenceSet) {
    let mut visitor = RefVisitor {
        hidden_receivers: &mut members.hidden_receivers,
        generated: false,
        in_opaque: false,
        opaque_refs: crate::fx::fx_set(),
        capture_lines,
        references: crate::fx::fx_set(),
        paths: crate::fx::fx_set(),
        path: String::new(),
        method_calls: crate::fx::fx_set(),
        words: TypeWords::default(),
        renames: Vec::new(),
        imported: Vec::new(),
        collect_local_names,
    };
    visitor.visit_file(file);
    members.exports_complete &= !visitor.generated;
    members.opaque_refs = opaque::is_rust_ref_opaque(&visitor);
    visitor.renames.sort_unstable();
    visitor.renames.dedup();
    members.renames = visitor.renames;
    if collect_local_names {
        visitor.imported.sort_unstable();
        visitor.imported.dedup();
        members.local_names = visitor.imported;
    }
    let mut references: Vec<_> = visitor.references.into_iter().collect();
    references.sort_unstable();
    let modules = path_modules(&visitor.paths, module);
    members.method_calls = visitor.method_calls;
    let type_paths = visitor.words.finish(&visitor.paths);
    (references, modules, visitor.paths, type_paths)
}

struct RefVisitor<'a, 'ast> {
    hidden_receivers: &'a mut ReferenceSet,
    generated: bool,
    in_opaque: bool,
    opaque_refs: ReferenceSet,
    capture_lines: &'a mut BTreeMap<String, u32>,
    references: ReferenceSet,
    paths: ReferenceSet,
    /// The dotted path being read. Most names repeat, so only a new one is copied.
    path: String,
    /// Names called on a value, whose type the path alone does not say.
    method_calls: ReferenceSet,
    words: TypeWords<'ast>,
    /// What each `use … as` renames a name to.
    renames: Vec<(String, String)>,
    /// What the `use` lines take, under the name it is declared with.
    imported: Vec<String>,
    collect_local_names: bool,
}

impl RefVisitor<'_, '_> {
    fn record_name(&mut self, name: &str) {
        record_new(&mut self.references, name);
    }

    fn record_ident(&mut self, ident: &Ident) {
        self.path.clear();
        self.push_segment(ident);
    }

    fn push_segment(&mut self, ident: &Ident) {
        opaque::push_segment(self, ident);
    }

    fn finish_path(&mut self) {
        self.words.read(&self.path);
        if self.path.contains('.') && !self.paths.contains(&self.path) {
            self.paths.insert(self.path.clone());
        }
    }
}

impl<'ast> Visit<'ast> for RefVisitor<'_, 'ast> {
    fn visit_path(&mut self, node: &'ast Path) {
        self.path.clear();
        for segment in &node.segments {
            self.push_segment(&segment.ident);
        }
        self.finish_path();
        for segment in &node.segments {
            visit::visit_path_arguments(self, &segment.arguments);
        }
    }

    fn visit_trait_item_fn(&mut self, item: &'ast syn::TraitItemFn) {
        if item.sig.receiver().is_some() {
            self.hidden_receivers.insert(item.sig.ident.to_string());
        }
        visit::visit_trait_item_fn(self, item);
    }
    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        if matches!(item.vis, syn::Visibility::Inherited) && item.sig.receiver().is_some() {
            self.hidden_receivers.insert(item.sig.ident.to_string());
        }
        visit::visit_impl_item_fn(self, item);
    }
    fn visit_item_impl(&mut self, node: &'ast ItemImpl) {
        let previous = self.words.enter(&node.self_ty);
        visit::visit_item_impl(self, node);
        self.words.leave(previous);
    }

    fn visit_item_type(&mut self, node: &'ast ItemType) {
        self.words.alias(node);
        visit::visit_item_type(self, node);
    }

    fn visit_expr_path(&mut self, node: &'ast ExprPath) {
        self.words.qualified(node);
        visit::visit_expr_path(self, node);
    }

    fn visit_use_tree(&mut self, node: &'ast UseTree) {
        match node {
            UseTree::Name(syn::UseName { ident })
            | UseTree::Rename(syn::UseRename { ident, .. }) => {
                self.record_ident(ident);
                if self.collect_local_names {
                    self.imported.push(self.path.clone());
                }
                if let UseTree::Rename(rename) = node {
                    self.renames
                        .push((self.path.clone(), rename.rename.to_string()));
                }
            }
            UseTree::Path(path) => {
                self.record_ident(&path.ident);
                self.visit_use_tree(&path.tree);
            }
            UseTree::Group(group) => {
                for item in &group.items {
                    self.visit_use_tree(item);
                }
            }
            UseTree::Glob(_) => {}
        }
    }

    fn visit_expr_method_call(&mut self, node: &'ast ExprMethodCall) {
        self.record_ident(&node.method);
        if !self.method_calls.contains(&self.path) {
            self.method_calls.insert(self.path.clone());
        }
        visit::visit_expr_method_call(self, node);
    }

    fn visit_macro(&mut self, node: &'ast Macro) {
        // Even a block-local macro can export a crate-level name.
        self.generated = true;
        if !node.path.is_ident("macro_rules") {
            self.visit_path(&node.path);
        }
        opaque::record_opaque_macro(self, node, template_index(&node.path));
    }

    fn visit_attribute(&mut self, node: &'ast Attribute) {
        if node.path().is_ident("doc") {
            return;
        }
        self.generated = true;
        if let syn::Meta::List(list) = &node.meta {
            self.visit_path(&list.path);
            opaque::record_opaque_attr(self, node, list.tokens.clone());
        }
    }
}

#[cfg(test)]
#[path = "rust_syn_refs_tests.rs"]
mod tests;
