mod generics;
mod inline_modules;
use std::path::PathBuf;
use syn::ext::IdentExt;
use syn::visit::{self, Visit};
mod imports;
mod macros;
mod module_attributes;
mod paths;
use imports::collect_use;
pub(super) use imports::Binding;
use module_attributes::{cfg_test, module_path};

#[derive(Default)]
pub(super) struct Parsed {
    pub(super) test_only: bool,
    pub(super) has_test_functions: bool,
    pub(super) paths: Vec<ScopedPath>,
    pub(super) modules: Vec<Module>,
    pub(super) inline: Vec<Inline>,
    pub(super) inline_modules: Vec<(Vec<String>, String)>,
    pub(super) types: Vec<(Vec<String>, String)>,
    pub(super) bindings: Vec<Binding>,
    scope: Vec<String>,
    directory: PathBuf,
    source_relative: bool,
    block: Option<usize>,
    pub(super) blocks: Vec<Block>,
    test_module_depth: usize,
    generic_types: Vec<String>,
}

pub(super) struct Block {
    pub(super) parent: Option<usize>,
    pub(super) bindings: Vec<Binding>,
    pub(super) type_names: Vec<(Vec<String>, String)>,
}

#[derive(Clone)]
pub(super) struct ScopedPath {
    pub(super) block: Option<usize>,
    pub(super) scope: Vec<String>,
    pub(super) segments: Vec<String>,
    pub(super) absolute: bool,
    pub(super) import: Option<bool>,
}

pub(super) struct Module {
    pub(super) scope: Vec<String>,
    pub(super) name: String,
    pub(super) directory: PathBuf,
    pub(super) source_relative: bool,
    pub(super) path: Option<PathBuf>,
    pub(super) test_only: bool,
}

pub(super) struct Inline {
    pub(super) parent: Vec<String>,
    pub(super) name: String,
    pub(super) line: usize,
    pub(super) paths: Vec<ScopedPath>,
}

pub(super) fn parse(source: &str) -> syn::Result<Parsed> {
    let syntax = syn::parse_file(source)?;
    let mut parsed = Parsed {
        test_only: syntax.attrs.iter().any(cfg_test),
        ..Parsed::default()
    };
    parsed.visit_file(&syntax);
    Ok(parsed)
}

impl<'ast> Visit<'ast> for Parsed {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        let enclosing = std::mem::take(&mut self.generic_types);
        self.add_generic_types(generics::item_generics(item));
        let name = match item {
            syn::Item::Struct(item) => Some(&item.ident),
            syn::Item::Enum(item) => Some(&item.ident),
            syn::Item::Union(item) => Some(&item.ident),
            syn::Item::Trait(item) => Some(&item.ident),
            syn::Item::Type(item) => Some(&item.ident),
            _ => None,
        };
        if let Some(name) = name {
            let types = match self.block {
                Some(index) => &mut self.blocks[index].type_names,
                None => &mut self.types,
            };
            types.push((self.scope.clone(), name.unraw().to_string()));
        }
        if let syn::Item::Impl(item) = item {
            if let Some((path, _)) = &item.trait_ {
                self.record_path(path, None);
            }
        }
        visit::visit_item(self, item);
        self.generic_types = enclosing;
    }

    fn visit_impl_item(&mut self, item: &'ast syn::ImplItem) {
        self.visit_associated_generics(generics::impl_generics(item), |parsed| {
            visit::visit_impl_item(parsed, item);
        });
    }

    fn visit_trait_item(&mut self, item: &'ast syn::TraitItem) {
        self.visit_associated_generics(generics::trait_generics(item), |parsed| {
            visit::visit_trait_item(parsed, item);
        });
    }

    fn visit_block(&mut self, block: &'ast syn::Block) {
        let parent = self.block.replace(self.blocks.len());
        self.blocks.push(Block {
            parent,
            bindings: Vec::new(),
            type_names: Vec::new(),
        });
        visit::visit_block(self, block);
        self.block = parent;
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

    fn visit_item_fn(&mut self, function: &'ast syn::ItemFn) {
        if self.scope.is_empty() && self.block.is_none() {
            self.has_test_functions |= function
                .attrs
                .iter()
                .any(|attr| attr.path().is_ident("test"));
        }
        visit::visit_item_fn(self, function);
    }

    fn visit_item_mod(&mut self, module: &'ast syn::ItemMod) {
        self.record_module(module);
    }

    fn visit_item_use(&mut self, usage: &'ast syn::ItemUse) {
        for (segments, alias) in collect_use(&usage.tree) {
            let path = ScopedPath {
                block: self.block,
                scope: self.scope.clone(),
                segments,
                absolute: usage.leading_colon.is_some(),
                import: Some(true),
            };
            if let Some(name) = alias {
                self.add_binding(name, &path);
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
