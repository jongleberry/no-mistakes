use std::path::PathBuf;
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
mod imports;
mod macros;
mod module_attributes;
use imports::{collect_use, Binding};
use module_attributes::{cfg_test, module_path};

#[derive(Default)]
pub(super) struct Parsed {
    pub(super) paths: Vec<ScopedPath>,
    pub(super) modules: Vec<Module>,
    pub(super) inline: Vec<Inline>,
    pub(super) inline_modules: Vec<(Vec<String>, String)>,
    pub(super) types: Vec<(Vec<String>, String)>,
    pub(super) bindings: Vec<Binding>,
    scope: Vec<String>,
    directory: PathBuf,
    block_depth: usize,
    test_module_depth: usize,
}

#[derive(Clone)]
pub(super) struct ScopedPath {
    pub(super) scope: Vec<String>,
    pub(super) segments: Vec<String>,
    pub(super) absolute: bool,
    pub(super) import: Option<bool>,
}

pub(super) struct Module {
    pub(super) scope: Vec<String>,
    pub(super) name: String,
    pub(super) directory: PathBuf,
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
        if let Some(name) = name.filter(|_| self.block_depth == 0) {
            self.types
                .push((self.scope.clone(), name.unraw().to_string()));
        }
        if let syn::Item::Impl(item) = item {
            if let Some((path, _)) = &item.trait_ {
                self.record_path(path, None);
            }
        }
        visit::visit_item(self, item);
    }

    fn visit_block(&mut self, block: &'ast syn::Block) {
        self.block_depth += 1;
        visit::visit_block(self, block);
        self.block_depth -= 1;
    }

    fn visit_pat_struct(&mut self, pattern: &'ast syn::PatStruct) {
        self.record_path(&pattern.path, pattern.qself.as_ref());
        visit::visit_pat_struct(self, pattern);
    }

    fn visit_pat_tuple_struct(&mut self, pattern: &'ast syn::PatTupleStruct) {
        self.record_path(&pattern.path, pattern.qself.as_ref());
        visit::visit_pat_tuple_struct(self, pattern);
    }

    fn visit_expr_struct(&mut self, expression: &'ast syn::ExprStruct) {
        self.record_path(&expression.path, expression.qself.as_ref());
        visit::visit_expr_struct(self, expression);
    }

    fn visit_item_mod(&mut self, module: &'ast syn::ItemMod) {
        let name = module.ident.unraw().to_string();
        let path = module_path(module);
        if self.block_depth != 0 {
            visit::visit_item_mod(self, module);
            return;
        }
        if module.content.is_none() {
            self.modules.push(Module {
                scope: self.scope.clone(),
                name,
                directory: self.directory.clone(),
                path,
            });
        } else {
            self.inline_modules.push((self.scope.clone(), name.clone()));
            self.scope.push(name.clone());
            let directory = self
                .directory
                .join(path.unwrap_or_else(|| PathBuf::from(&name)));
            let previous = std::mem::replace(&mut self.directory, directory);
            let start = self.paths.len();
            let is_test_module = module.attrs.iter().any(cfg_test);
            self.test_module_depth += usize::from(is_test_module);
            visit::visit_item_mod(self, module);
            self.test_module_depth -= usize::from(is_test_module);
            self.directory = previous;
            if is_test_module {
                let paths = if self.test_module_depth == 0 {
                    self.paths.split_off(start)
                } else {
                    self.paths[start..].to_vec()
                };
                self.inline.push(Inline {
                    parent: self.scope[..self.scope.len() - 1].to_vec(),
                    name,
                    line: module.span().start().line,
                    paths,
                });
            }
            self.scope.pop();
        }
    }

    fn visit_item_use(&mut self, usage: &'ast syn::ItemUse) {
        for (segments, alias) in collect_use(&usage.tree) {
            let path = ScopedPath {
                scope: self.scope.clone(),
                segments,
                absolute: usage.leading_colon.is_some(),
                import: Some(true),
            };
            if let Some(name) = alias.filter(|_| self.block_depth == 0) {
                self.bindings.push(Binding {
                    name,
                    path: path.clone(),
                });
            }
            self.paths.push(path);
        }
    }

    fn visit_item_extern_crate(&mut self, item: &'ast syn::ItemExternCrate) {
        imports::extern_crate(self, item);
    }
    fn visit_macro(&mut self, invocation: &'ast syn::Macro) {
        self.record_path(&invocation.path, None);
        macros::visit(self, invocation);
    }

    fn visit_expr_path(&mut self, expression: &'ast syn::ExprPath) {
        self.record_path(&expression.path, expression.qself.as_ref());
        visit::visit_expr_path(self, expression);
    }

    fn visit_trait_bound(&mut self, bound: &'ast syn::TraitBound) {
        self.record_path(&bound.path, None);
        visit::visit_trait_bound(self, bound);
    }

    fn visit_type_path(&mut self, ty: &'ast syn::TypePath) {
        self.record_path(&ty.path, ty.qself.as_ref());
        visit::visit_type_path(self, ty);
    }
}

impl Parsed {
    fn record_path(&mut self, path: &syn::Path, qualified: Option<&syn::QSelf>) {
        let module_segments = qualified.map_or(path.segments.len(), |qualifier| qualifier.position);
        if module_segments > 1 {
            self.paths.push(ScopedPath {
                scope: self.scope.clone(),
                absolute: path.leading_colon.is_some(),
                import: Some(false),
                segments: path
                    .segments
                    .iter()
                    .take(module_segments)
                    .map(|segment| segment.ident.unraw().to_string())
                    .collect(),
            });
        }
    }
}
