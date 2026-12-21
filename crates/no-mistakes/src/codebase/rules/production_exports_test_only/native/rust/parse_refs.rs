use super::parse::{ParsedRustFile, RustIdentRef, RustPathRef};
use super::parse_attrs::{collect_use_tree, has_cfg_test};
use proc_macro2::{TokenStream, TokenTree};
use syn::visit::{self, Visit};
use syn::{Block, ItemFn, ItemImpl, ItemMod, ItemUse, Macro, Path};

pub(super) fn collect_refs(file: &syn::File, out: &mut ParsedRustFile) {
    let mut visitor = RefVisitor {
        mod_path: Vec::new(),
        scope: Vec::new(),
        next_scope: 0,
        in_cfg_test: false,
        out,
    };
    visitor.visit_file(file);
}

struct RefVisitor<'a> {
    mod_path: Vec<String>,
    scope: Vec<usize>,
    next_scope: usize,
    in_cfg_test: bool,
    out: &'a mut ParsedRustFile,
}

impl<'ast> Visit<'ast> for RefVisitor<'_> {
    fn visit_block(&mut self, node: &'ast Block) {
        self.next_scope += 1;
        self.scope.push(self.next_scope);
        visit::visit_block(self, node);
        self.scope.pop();
    }

    fn visit_item_use(&mut self, node: &'ast ItemUse) {
        if self.scope.is_empty() {
            return;
        }
        let in_test = self.in_cfg_test || has_cfg_test(&node.attrs);
        let mut prefix = Vec::new();
        collect_use_tree(
            &node.tree,
            &self.mod_path,
            &self.scope,
            &mut prefix,
            false,
            in_test,
            self.out,
        );
    }

    fn visit_item_mod(&mut self, node: &'ast ItemMod) {
        let prev_test = self.in_cfg_test;
        if has_cfg_test(&node.attrs) {
            self.in_cfg_test = true;
        }
        if let Some((_, items)) = &node.content {
            self.mod_path.push(node.ident.to_string());
            for item in items {
                self.visit_item(item);
            }
            self.mod_path.pop();
        }
        self.in_cfg_test = prev_test;
    }

    fn visit_item_fn(&mut self, node: &'ast ItemFn) {
        let prev = self.in_cfg_test;
        if has_cfg_test(&node.attrs) {
            self.in_cfg_test = true;
        }
        visit::visit_item_fn(self, node);
        self.in_cfg_test = prev;
    }

    fn visit_item_impl(&mut self, node: &'ast ItemImpl) {
        let prev = self.in_cfg_test;
        if has_cfg_test(&node.attrs) {
            self.in_cfg_test = true;
        }
        visit::visit_item_impl(self, node);
        self.in_cfg_test = prev;
    }

    fn visit_path(&mut self, node: &'ast Path) {
        let segs: Vec<String> = node.segments.iter().map(|s| s.ident.to_string()).collect();
        if segs.len() >= 2 {
            self.out.path_refs.push(RustPathRef {
                mod_path: self.mod_path.clone(),
                scope: self.scope.clone(),
                segments: segs,
                in_cfg_test: self.in_cfg_test,
            });
        } else if let [ident] = segs.as_slice() {
            self.out.ident_refs.push(RustIdentRef {
                mod_path: self.mod_path.clone(),
                scope: self.scope.clone(),
                name: ident.clone(),
                in_cfg_test: self.in_cfg_test,
            });
        }
        visit::visit_path(self, node);
    }

    fn visit_macro(&mut self, node: &'ast Macro) {
        if node.path.is_ident("include") && !self.in_cfg_test {
            let line = node
                .path
                .segments
                .first()
                .map_or(1, |s| s.ident.span().start().line.max(1));
            self.out.unanalyzable.push((
                line,
                "Rust include!() macro prevents static proof of production consumers".to_owned(),
            ));
        }
        scan_tokens(
            node.tokens.clone(),
            &self.mod_path,
            &self.scope,
            self.in_cfg_test,
            self.out,
        );
        visit::visit_macro(self, node);
    }
}

fn scan_tokens(
    stream: TokenStream,
    mod_path: &[String],
    scope: &[usize],
    in_cfg_test: bool,
    out: &mut ParsedRustFile,
) {
    let tokens: Vec<TokenTree> = stream.into_iter().collect();
    let mut i = 0;
    while i < tokens.len() {
        match &tokens[i] {
            TokenTree::Group(g) => {
                scan_tokens(g.stream(), mod_path, scope, in_cfg_test, out);
                i += 1;
            }
            TokenTree::Ident(id) => {
                let mut segs = vec![id.to_string()];
                let mut j = i + 1;
                while j + 2 < tokens.len()
                    && is_colon(&tokens[j])
                    && is_colon(&tokens[j + 1])
                {
                    if let TokenTree::Ident(next) = &tokens[j + 2] {
                        segs.push(next.to_string());
                        j += 3;
                    } else {
                        break;
                    }
                }
                if segs.len() >= 2 {
                    out.path_refs.push(RustPathRef {
                        mod_path: mod_path.to_vec(),
                        scope: scope.to_vec(),
                        segments: segs,
                        in_cfg_test,
                    });
                } else {
                    out.ident_refs.push(RustIdentRef {
                        mod_path: mod_path.to_vec(),
                        scope: scope.to_vec(),
                        name: segs.remove(0),
                        in_cfg_test,
                    });
                }
                i = j;
            }
            _ => i += 1,
        }
    }
}

fn is_colon(tree: &TokenTree) -> bool {
    matches!(tree, TokenTree::Punct(p) if p.as_char() == ':')
}
