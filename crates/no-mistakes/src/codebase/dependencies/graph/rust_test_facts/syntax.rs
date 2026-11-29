use std::path::PathBuf;
use syn::parse::{Parse, Parser};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};

#[derive(Default)]
pub(super) struct Parsed {
    pub(super) paths: Vec<Vec<String>>,
    pub(super) modules: Vec<Module>,
    pub(super) inline: Vec<Inline>,
}

pub(super) struct Module {
    pub(super) name: String,
    pub(super) path: Option<PathBuf>,
}

pub(super) struct Inline {
    pub(super) name: String,
    pub(super) line: usize,
    pub(super) paths: Vec<Vec<String>>,
}

pub(super) fn parse(source: &str) -> syn::Result<Parsed> {
    let syntax = syn::parse_file(source)?;
    let mut parsed = Parsed::default();
    parsed.visit_file(&syntax);
    Ok(parsed)
}

impl<'ast> Visit<'ast> for Parsed {
    fn visit_item_mod(&mut self, module: &'ast syn::ItemMod) {
        let name = module.ident.to_string();
        if module.content.is_none() {
            let path = module.attrs.iter().find_map(|attribute| {
                let syn::Meta::NameValue(meta) = &attribute.meta else {
                    return None;
                };
                let syn::Expr::Lit(value) = &meta.value else {
                    return None;
                };
                let syn::Lit::Str(literal) = &value.lit else {
                    return None;
                };
                meta.path
                    .is_ident("path")
                    .then(|| PathBuf::from(literal.value()))
            });
            self.modules.push(Module { name, path });
        } else if module.attrs.iter().any(cfg_test) {
            let mut body = Self::default();
            visit::visit_item_mod(&mut body, module);
            self.inline.push(Inline {
                name,
                line: module.span().start().line,
                paths: body.paths,
            });
        } else {
            visit::visit_item_mod(self, module);
        }
    }

    fn visit_item_use(&mut self, usage: &'ast syn::ItemUse) {
        collect_use(&usage.tree, &mut Vec::new(), &mut self.paths);
    }

    fn visit_expr_path(&mut self, expression: &'ast syn::ExprPath) {
        if expression.qself.is_none() && expression.path.segments.len() > 1 {
            self.paths.push(
                expression
                    .path
                    .segments
                    .iter()
                    .map(|segment| segment.ident.to_string())
                    .collect(),
            );
        }
        visit::visit_expr_path(self, expression);
    }

    fn visit_type_path(&mut self, ty: &'ast syn::TypePath) {
        if ty.qself.is_none() && ty.path.segments.len() > 1 {
            self.paths.push(
                ty.path
                    .segments
                    .iter()
                    .map(|segment| segment.ident.to_string())
                    .collect(),
            );
        }
        visit::visit_type_path(self, ty);
    }
}

fn cfg_test(attribute: &syn::Attribute) -> bool {
    attribute.path().is_ident("cfg")
        && syn::Meta::parse
            .parse2(match &attribute.meta {
                syn::Meta::List(list) => list.tokens.clone(),
                _ => return false,
            })
            .is_ok_and(|meta| matches!(meta, syn::Meta::Path(path) if path.is_ident("test")))
}

fn collect_use(tree: &syn::UseTree, prefix: &mut Vec<String>, paths: &mut Vec<Vec<String>>) {
    match tree {
        syn::UseTree::Path(path) => {
            prefix.push(path.ident.to_string());
            collect_use(&path.tree, prefix, paths);
            prefix.pop();
        }
        syn::UseTree::Group(group) => {
            for member in &group.items {
                collect_use(member, prefix, paths);
            }
        }
        syn::UseTree::Name(name) => record(prefix, &name.ident, paths),
        syn::UseTree::Rename(rename) => record(prefix, &rename.ident, paths),
        syn::UseTree::Glob(_) => paths.push(prefix.clone()),
    }
}

fn record(prefix: &[String], ident: &syn::Ident, paths: &mut Vec<Vec<String>>) {
    let mut path = prefix.to_vec();
    if *ident != "self" || path.is_empty() {
        path.push(ident.to_string());
    }
    paths.push(path);
}
