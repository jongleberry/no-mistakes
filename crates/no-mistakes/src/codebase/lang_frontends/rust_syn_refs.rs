#[path = "rust_syn_format.rs"]
mod format_captures;
#[path = "rust_syn_tokens.rs"]
mod tokens;
#[path = "rust_syn_type_words.rs"]
mod type_words;
use super::{is_rust_keyword_or_primitive, path_modules, template_index, RustMembers};
use crate::fx::FxHashSet;
use proc_macro2::Ident;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use syn::visit::{self, Visit};
use syn::{Attribute, ExprMethodCall, ExprPath, File, ItemImpl, ItemType, Macro, Path, UseTree};
use type_words::TypeWords;

pub(super) fn collect_references(
    file: &File,
    module: Option<&str>,
    capture_lines: &mut BTreeMap<String, u32>,
    members: &mut RustMembers,
) -> (Vec<String>, Vec<String>) {
    let mut visitor = RefVisitor {
        capture_lines,
        references: crate::fx::fx_set(),
        paths: crate::fx::fx_set(),
        path: String::new(),
        method_calls: BTreeSet::new(),
        words: TypeWords::default(),
        renames: BTreeMap::new(),
    };
    visitor.visit_file(file);
    members.renames = visitor.renames;
    let mut references: Vec<_> = visitor.references.into_iter().collect();
    references.sort_unstable();
    let modules = path_modules(&visitor.paths, module);
    members.method_calls = visitor.method_calls;
    members.type_paths = visitor.words.finish(&visitor.paths);
    members.paths = visitor.paths.into_iter().collect();
    (references, modules)
}

struct RefVisitor<'a> {
    capture_lines: &'a mut BTreeMap<String, u32>,
    references: FxHashSet<String>,
    paths: FxHashSet<String>,
    /// The dotted path being read. Most names repeat, so only a new one is copied.
    path: String,
    /// Names called on a value, whose type the path alone does not say.
    method_calls: BTreeSet<String>,
    words: TypeWords,
    /// What each `use … as` renames a name to.
    renames: BTreeMap<String, BTreeSet<String>>,
}

impl RefVisitor<'_> {
    fn record_name(&mut self, name: &str) {
        record_new(&mut self.references, name);
    }

    fn record_ident(&mut self, ident: &Ident) {
        self.path.clear();
        self.push_segment(ident);
    }

    fn push_segment(&mut self, ident: &Ident) {
        if !self.path.is_empty() {
            self.path.push('.');
        }
        let start = self.path.len();
        let _ = write!(self.path, "{ident}");
        record_new(&mut self.references, &self.path[start..]);
    }

    fn finish_path(&mut self) {
        self.words.read(&self.path);
        if self.path.contains('.') && !self.paths.contains(&self.path) {
            self.paths.insert(self.path.clone());
        }
    }
}

impl<'ast> Visit<'ast> for RefVisitor<'_> {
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
            UseTree::Name(name) => self.record_ident(&name.ident),
            UseTree::Rename(rename) => {
                self.record_ident(&rename.ident);
                let names = self.renames.entry(rename.ident.to_string()).or_default();
                names.insert(rename.rename.to_string());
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
        self.method_calls.insert(node.method.to_string());
        visit::visit_expr_method_call(self, node);
    }

    fn visit_macro(&mut self, node: &'ast Macro) {
        if !node.path.is_ident("macro_rules") {
            self.visit_path(&node.path);
        }
        let template = template_index(&node.path);
        self.record_token_idents(node.tokens.clone(), template);
    }

    fn visit_attribute(&mut self, node: &'ast Attribute) {
        if node.path().is_ident("doc") {
            return;
        }
        if let syn::Meta::List(list) = &node.meta {
            self.visit_path(&list.path);
            self.record_token_idents(list.tokens.clone(), None);
        }
    }
}

fn record_new(references: &mut FxHashSet<String>, name: &str) {
    if !references.contains(name) && !is_rust_keyword_or_primitive(name) {
        references.insert(name.to_owned());
    }
}

#[cfg(test)]
#[path = "rust_syn_refs_tests.rs"]
mod tests;
