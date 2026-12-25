#[path = "rust_syn_format.rs"]
mod format_captures;
use super::super::rust_use;
use super::{is_rust_keyword_or_primitive, template_index};
use crate::fx::FxHashSet;
use proc_macro2::{Ident, TokenStream, TokenTree};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use syn::visit::{self, Visit};
use syn::{Attribute, ExprMethodCall, File, Macro, Path, UseTree};

pub(super) fn collect_references(
    file: &File,
    module: Option<&str>,
    capture_lines: &mut BTreeMap<String, u32>,
) -> (Vec<String>, Vec<String>, BTreeSet<String>) {
    let mut visitor = RefVisitor {
        capture_lines,
        references: crate::fx::fx_set(),
        paths: crate::fx::fx_set(),
        path: String::new(),
        method_calls: BTreeSet::new(),
    };
    visitor.visit_file(file);
    let mut references: Vec<_> = visitor.references.into_iter().collect();
    references.sort_unstable();
    let modules = path_modules(&visitor.paths, module);
    (references, modules, visitor.method_calls)
}

/// Every module that a dotted path runs through.
fn path_modules(paths: &FxHashSet<String>, module: Option<&str>) -> Vec<String> {
    let mut modules = BTreeSet::new();
    for path in paths {
        let (kind, rest) = match path.split_once('.') {
            Some((kind @ ("crate" | "super" | "self"), rest)) => (kind, rest),
            _ => ("self", path.as_str()),
        };
        let qualified = rust_use::qualify_rust_use(kind, rest, module);
        modules.extend(rust_use::rust_path_prefixes(&qualified));
    }
    modules.into_iter().collect()
}

struct RefVisitor<'a> {
    capture_lines: &'a mut BTreeMap<String, u32>,
    references: FxHashSet<String>,
    paths: FxHashSet<String>,
    /// The dotted path being read. Most names repeat, so only a new one is copied.
    path: String,
    /// Names called on a value, whose type the path alone does not say.
    method_calls: BTreeSet<String>,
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
        if self.path.contains('.') && !self.paths.contains(&self.path) {
            self.paths.insert(self.path.clone());
        }
    }

    fn record_token_idents(&mut self, tokens: TokenStream, mut template: Option<usize>) {
        let trees: Vec<TokenTree> = tokens.into_iter().collect();
        let mut idx = 0;
        while idx < trees.len() {
            match &trees[idx] {
                TokenTree::Ident(ident) => {
                    let after_dot = idx.checked_sub(1).and_then(|i| trees.get(i));
                    if matches!(after_dot, Some(TokenTree::Punct(dot)) if dot.as_char() == '.')
                        && matches!(trees.get(idx + 1), Some(TokenTree::Group(_)))
                    {
                        self.method_calls.insert(ident.to_string());
                    }
                    self.record_ident(ident);
                    while idx + 3 < trees.len()
                        && is_colon(&trees[idx + 1])
                        && is_colon(&trees[idx + 2])
                    {
                        if let TokenTree::Ident(next) = &trees[idx + 3] {
                            self.push_segment(next);
                            idx += 3;
                        } else {
                            break;
                        }
                    }
                    self.finish_path();
                }
                TokenTree::Group(group) => {
                    self.record_token_idents(group.stream(), None);
                }
                TokenTree::Punct(p) if p.as_char() == ',' => {
                    template = template.and_then(|i| i.checked_sub(1));
                }
                TokenTree::Literal(lit) if template == Some(0) => {
                    if syn::parse2::<syn::LitStr>(TokenTree::Literal(lit.clone()).into()).is_ok() {
                        self.record_format_captures(
                            &lit.to_string(),
                            lit.span().start().line as u32,
                        );
                    }
                }
                TokenTree::Punct(_) | TokenTree::Literal(_) => {}
            }
            idx += 1;
        }
    }

    fn record_format_captures(&mut self, template: &str, line: u32) {
        for (candidate, capture_line) in format_captures::extract_format_captures(template, line) {
            self.record_name(&candidate);
            self.capture_lines.entry(candidate).or_insert(capture_line);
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

    fn visit_use_tree(&mut self, node: &'ast UseTree) {
        match node {
            UseTree::Name(name) => self.record_ident(&name.ident),
            UseTree::Rename(rename) => self.record_ident(&rename.ident),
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

fn is_colon(tree: &TokenTree) -> bool {
    matches!(tree, TokenTree::Punct(p) if p.as_char() == ':')
}

#[cfg(test)]
#[path = "rust_syn_refs_tests.rs"]
mod tests;
