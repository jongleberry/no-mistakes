use std::path::PathBuf;
use syn::parse::{Parse, Parser};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};

#[derive(Default)]
pub(super) struct Parsed {
    pub(super) paths: Vec<ScopedPath>,
    pub(super) modules: Vec<Module>,
    pub(super) inline: Vec<Inline>,
    pub(super) inline_modules: Vec<(Vec<String>, String)>,
    pub(super) types: Vec<(Vec<String>, String)>,
    scope: Vec<String>,
}

pub(super) struct ScopedPath {
    pub(super) scope: Vec<String>,
    pub(super) segments: Vec<String>,
}

pub(super) struct Module {
    pub(super) scope: Vec<String>,
    pub(super) name: String,
    pub(super) path: Option<PathBuf>,
}

pub(super) struct Inline {
    pub(super) parent: Vec<String>,
    pub(super) name: String,
    pub(super) line: usize,
    pub(super) paths: Vec<ScopedPath>,
}

pub(super) fn parse(source: &str) -> syn::Result<Parsed> {
    let syntax = syn::parse_file(source)?;
    let mut parsed = Parsed::default();
    parsed.visit_file(&syntax);
    Ok(parsed)
}

impl<'ast> Visit<'ast> for Parsed {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        let name = match item {
            syn::Item::Struct(item) => Some(&item.ident),
            syn::Item::Enum(item) => Some(&item.ident),
            syn::Item::Union(item) => Some(&item.ident),
            syn::Item::Trait(item) => Some(&item.ident),
            syn::Item::Type(item) => Some(&item.ident),
            _ => None,
        };
        if let Some(name) = name {
            self.types.push((self.scope.clone(), name.to_string()));
        }
        visit::visit_item(self, item);
    }

    fn visit_expr_struct(&mut self, expression: &'ast syn::ExprStruct) {
        if expression.qself.is_none() {
            self.record_path(&expression.path);
        }
        visit::visit_expr_struct(self, expression);
    }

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
            self.modules.push(Module {
                scope: self.scope.clone(),
                name,
                path,
            });
        } else {
            self.inline_modules.push((self.scope.clone(), name.clone()));
            self.scope.push(name.clone());
            let start = self.paths.len();
            visit::visit_item_mod(self, module);
            if module.attrs.iter().any(cfg_test) {
                self.inline.push(Inline {
                    parent: self.scope[..self.scope.len() - 1].to_vec(),
                    name,
                    line: module.span().start().line,
                    paths: self.paths.split_off(start),
                });
            }
            self.scope.pop();
        }
    }

    fn visit_item_use(&mut self, usage: &'ast syn::ItemUse) {
        let mut paths = Vec::new();
        collect_use(&usage.tree, &mut Vec::new(), &mut paths);
        self.paths
            .extend(paths.into_iter().map(|segments| ScopedPath {
                scope: self.scope.clone(),
                segments,
            }));
    }

    fn visit_macro(&mut self, invocation: &'ast syn::Macro) {
        const ASSERTIONS: &[&str] = &[
            "assert",
            "assert_eq",
            "assert_ne",
            "debug_assert",
            "debug_assert_eq",
            "debug_assert_ne",
        ];
        if !ASSERTIONS
            .iter()
            .any(|&name| invocation.path.is_ident(name))
        {
            return;
        }
        let arguments = syn::punctuated::Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated;
        if let Ok(expressions) = arguments.parse2(invocation.tokens.clone()) {
            for expression in &expressions {
                visit::visit_expr(self, expression);
            }
        }
    }

    fn visit_expr_path(&mut self, expression: &'ast syn::ExprPath) {
        if expression.qself.is_none() {
            self.record_path(&expression.path);
        }
        visit::visit_expr_path(self, expression);
    }

    fn visit_type_path(&mut self, ty: &'ast syn::TypePath) {
        if ty.qself.is_none() {
            self.record_path(&ty.path);
        }
        visit::visit_type_path(self, ty);
    }
}

impl Parsed {
    fn record_path(&mut self, path: &syn::Path) {
        if path.segments.len() > 1 {
            self.paths.push(ScopedPath {
                scope: self.scope.clone(),
                segments: path
                    .segments
                    .iter()
                    .map(|segment| segment.ident.to_string())
                    .collect(),
            });
        }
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
