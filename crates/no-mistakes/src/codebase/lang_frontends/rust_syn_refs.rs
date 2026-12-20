use super::super::rust_use;
use super::{is_rust_keyword_or_primitive, template_index};
use proc_macro2::{Ident, TokenStream, TokenTree};
use std::collections::{BTreeMap, BTreeSet};
use syn::visit::{self, Visit};
use syn::{Attribute, ExprMethodCall, File, Macro, Path, UseTree};

pub(super) fn collect_references(
    file: &File,
    module: Option<&str>,
    capture_lines: &mut BTreeMap<String, u32>,
) -> (Vec<String>, Vec<String>) {
    let mut visitor = RefVisitor {
        module,
        capture_lines,
        references: BTreeSet::new(),
        path_modules: BTreeSet::new(),
    };
    visitor.visit_file(file);
    (
        visitor.references.into_iter().collect(),
        visitor.path_modules.into_iter().collect(),
    )
}

struct RefVisitor<'a> {
    module: Option<&'a str>,
    capture_lines: &'a mut BTreeMap<String, u32>,
    references: BTreeSet<String>,
    path_modules: BTreeSet<String>,
}

impl RefVisitor<'_> {
    fn record_name(&mut self, name: &str) {
        if !is_rust_keyword_or_primitive(name) {
            self.references.insert(name.to_string());
        }
    }

    fn record_ident(&mut self, ident: &Ident) {
        self.record_name(&ident.to_string());
    }

    fn record_path_segments(&mut self, segments: &[String]) {
        if segments.len() < 2 {
            return;
        }
        let (kind, rest) = match segments[0].as_str() {
            "crate" | "super" | "self" => (segments[0].as_str(), &segments[1..]),
            _ => ("self", segments),
        };
        if rest.is_empty() {
            return;
        }
        let joined = rest.join(".");
        let qualified = rust_use::qualify_rust_use(kind, &joined, self.module);
        for prefix in rust_use::rust_path_prefixes(&qualified) {
            self.path_modules.insert(prefix);
        }
    }

    fn record_token_idents(&mut self, tokens: TokenStream, mut template: Option<usize>) {
        let trees: Vec<TokenTree> = tokens.into_iter().collect();
        let mut idx = 0;
        while idx < trees.len() {
            match &trees[idx] {
                TokenTree::Ident(ident) => {
                    let mut segments = vec![ident.to_string()];
                    self.record_ident(ident);
                    while idx + 3 < trees.len()
                        && is_colon(&trees[idx + 1])
                        && is_colon(&trees[idx + 2])
                    {
                        if let TokenTree::Ident(next) = &trees[idx + 3] {
                            self.record_ident(next);
                            segments.push(next.to_string());
                            idx += 3;
                        } else {
                            break;
                        }
                    }
                    self.record_path_segments(&segments);
                }
                TokenTree::Group(group) => {
                    self.record_token_idents(group.stream(), None);
                }
                TokenTree::Punct(p) if p.as_char() == ',' => {
                    template = template.and_then(|i| i.checked_sub(1));
                }
                TokenTree::Literal(lit) if template == Some(0) => {
                    if let Ok(lit_str) =
                        syn::parse2::<syn::LitStr>(TokenTree::Literal(lit.clone()).into())
                    {
                        self.record_format_captures(
                            &lit_str.value(),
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
        let bytes = template.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'{' {
                if bytes.get(i + 1) == Some(&b'{') {
                    i += 2;
                    continue;
                }
                let start = i + 1;
                let mut end = start;
                while end < bytes.len() && bytes[end] != b'}' && bytes[end] != b':' {
                    end += 1;
                }
                if end < bytes.len() {
                    let candidate = &template[start..end];
                    if is_valid_ident(candidate) {
                        self.record_name(candidate);
                        self.capture_lines
                            .entry(candidate.to_owned())
                            .or_insert(line + template[..start].matches('\n').count() as u32);
                    }
                }
                i = end;
            }
            i += 1;
        }
    }
}

impl<'ast> Visit<'ast> for RefVisitor<'_> {
    fn visit_path(&mut self, node: &'ast Path) {
        let segments: Vec<String> = node
            .segments
            .iter()
            .map(|seg| seg.ident.to_string())
            .collect();
        self.record_path_segments(&segments);
        for segment in &node.segments {
            self.record_ident(&segment.ident);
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

fn is_colon(tree: &TokenTree) -> bool {
    matches!(tree, TokenTree::Punct(p) if p.as_char() == ':')
}

fn is_valid_ident(candidate: &str) -> bool {
    let mut chars = candidate.chars();
    matches!(chars.next(), Some(ch) if ch.is_ascii_alphabetic() || ch == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}
