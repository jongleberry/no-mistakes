mod conditional;
mod fixture_paths;
mod generics;
mod inline_modules;
mod libtest;
pub(super) mod literal_fragment;
mod locals;
use std::path::PathBuf;
use syn::visit::{self, Visit};
mod imports;
mod includes_fixtures;
pub(super) mod macros;
mod model;
pub(super) mod module_attributes;
mod names;
mod paths;
mod project;
mod singles;
pub(super) mod unexpanded;
mod written_path;
pub(super) use imports::Binding;
pub(super) use includes_fixtures::IncludeDecl;
pub(super) use model::{Block, Inline, Module, ScopedPath, Spot};
use module_attributes::{cfg_test, module_path};
pub(super) use names::{Decl, DeclKind, GlobUse, Visible};
pub(super) use project::{project, AliasArgument};

#[derive(Default)]
pub(super) struct Parsed {
    pub(super) has_trait_impl: bool,
    pub(super) origins: macros::origins::Origins,
    pub(super) formatting: macros::Dispatch,
    pub(super) std_feature_cfg: bool,
    pub(super) test_only: bool,
    pub(super) feature_modules: Vec<(Vec<String>, Vec<String>)>,
    pub(super) uncertain_modules: Vec<Vec<String>>,
    pub(super) test_names: Option<Vec<String>>,
    pub(super) has_test_functions: bool,
    pub(super) may_hold_tests: bool,
    pub(super) has_product_code: bool,
    pub(super) has_macro_def: bool,
    pub(super) has_macro_export: bool,
    pub(super) why: macros::conditions::Why,
    pub(super) unresolved_fixture_read: bool,
    pub(super) unjudgeable_include: bool,
    pub(super) unjudgeable_test_macro: bool,
    pub(super) opaque_item: bool,
    pub(super) paths: Vec<ScopedPath>,
    pub(super) modules: Vec<Module>,
    pub(super) includes: Vec<IncludeDecl>,
    /// Other files that this one names in plain tokens or a computed path.
    pub(super) unexpanded: unexpanded::Unexpanded,
    pub(super) rerun_paths: Vec<String>,
    /// Indices into fixture_refs for literal include_str!/include_bytes! only.
    pub(super) embeds: Vec<usize>,
    pub(super) fixture_refs: Vec<String>,
    pub(super) inline: Vec<Inline>,
    pub(super) inline_modules: Vec<(Vec<String>, String)>,
    /// Whether a build can lack this file, and the modules it can lack.
    pub(super) conditional: bool,
    pub(super) conditional_modules: Vec<(Vec<String>, String)>,
    pub(super) types: Vec<(Vec<String>, String)>,
    pub(super) bindings: Vec<Binding>,
    pub(super) macro_names: crate::fx::FxHashMap<String, usize>,
    pub(super) macro_defs: Vec<String>,
    item_include: bool,
    in_expr_macro: bool,
    scope: Vec<String>,
    directory: PathBuf,
    source_relative: bool,
    directories: Vec<unexpanded::Directory>,
    block: Option<usize>,
    glob: imports::Glob,
    embed_scope: imports::EmbedScope,
    pub(super) blocks: Vec<Block>,
    test_module_depth: usize,
    gated_depth: usize,
    generic_types: Vec<String>,
    pub(super) decls: Vec<Decl>,
    pub(super) globs: Vec<GlobUse>,
    pub(super) singles: Vec<ScopedPath>,
    pub(super) type_aliases: Vec<(String, ScopedPath, AliasArgument<String>)>,
    pub(super) inherent_impls: Vec<(ScopedPath, Vec<String>, Option<String>)>,
    pub(super) patterns: crate::fx::FxHashSet<(Vec<String>, String)>,
    pub(super) used_bindings: crate::fx::FxHashSet<(Vec<String>, String)>,
    single_names: singles::SingleNames,
    locals: Vec<String>,
    self_ty: Option<(Option<usize>, bool, Vec<String>)>,
}

impl<'ast> Visit<'ast> for Parsed {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        self.visit_item_scoped(item);
    }
    fn visit_impl_item(&mut self, i: &'ast syn::ImplItem) {
        if let syn::ImplItem::Fn(item) = i {
            self.formatting.method(&item.sig);
        }
        self.visit_associated_generics(generics::impl_generics(i), |p| p.visit_gated_impl_item(i));
    }
    fn visit_trait_item(&mut self, i: &'ast syn::TraitItem) {
        if let syn::TraitItem::Fn(item) = i {
            self.formatting.method(&item.sig);
        }
        self.visit_associated_generics(generics::trait_generics(i), |p| {
            p.visit_gated_trait_item(i);
        });
    }
    fn visit_block(&mut self, block: &'ast syn::Block) {
        imports::visit_block(self, block);
    }
    fn visit_pat_struct(&mut self, p: &'ast syn::PatStruct) {
        self.record_path(&p.path, p.qself.as_ref());
        visit::visit_pat_struct(self, p);
    }
    fn visit_pat_tuple_struct(&mut self, p: &'ast syn::PatTupleStruct) {
        self.record_path(&p.path, p.qself.as_ref());
        visit::visit_pat_tuple_struct(self, p);
    }
    fn visit_expr_struct(&mut self, e: &'ast syn::ExprStruct) {
        self.record_path(&e.path, e.qself.as_ref());
        visit::visit_expr_struct(self, e);
    }
    fn visit_item_fn(&mut self, f: &'ast syn::ItemFn) {
        libtest::record_function(self, f);
        visit::visit_item_fn(self, f);
    }
    fn visit_item_mod(&mut self, m: &'ast syn::ItemMod) {
        self.record_module(m);
    }
    fn visit_item_use(&mut self, usage: &'ast syn::ItemUse) {
        imports::record_use(self, usage);
    }
    fn visit_item_extern_crate(&mut self, item: &'ast syn::ItemExternCrate) {
        imports::extern_crate(self, item);
    }
    fn visit_item_macro(&mut self, item: &'ast syn::ItemMacro) {
        includes_fixtures::record_item_macro(self, item);
        self.record_macro_call(&item.mac.path);
    }
    fn visit_expr_method_call(&mut self, c: &'ast syn::ExprMethodCall) {
        if !includes_fixtures::record_method_chain(self, c) {
            visit::visit_expr_method_call(self, c);
        }
    }
    fn visit_expr_call(&mut self, c: &'ast syn::ExprCall) {
        includes_fixtures::record_helper_call(self, c);
        visit::visit_expr_call(self, c);
    }
    fn visit_lit_str(&mut self, l: &'ast syn::LitStr) {
        includes_fixtures::record_literal(self, &l.value());
    }
    fn visit_expr_macro(&mut self, i: &'ast syn::ExprMacro) {
        includes_fixtures::visit_expr_macro(self, i);
    }
    fn visit_macro(&mut self, i: &'ast syn::Macro) {
        let expr_pos = std::mem::take(&mut self.in_expr_macro);
        includes_fixtures::record_expr_macro(self, i, expr_pos);
        self.record_macro_call(&i.path);
        macros::visit(self, i);
    }
    fn visit_expr_path(&mut self, e: &'ast syn::ExprPath) {
        if !self.is_local(&e.path) {
            self.record_path(&e.path, e.qself.as_ref());
        }
        visit::visit_expr_path(self, e);
    }
    fn visit_trait_bound(&mut self, b: &'ast syn::TraitBound) {
        self.record_path(&b.path, None);
        visit::visit_trait_bound(self, b);
    }
    fn visit_type_path(&mut self, t: &'ast syn::TypePath) {
        self.record_path(&t.path, t.qself.as_ref());
        visit::visit_type_path(self, t);
    }
    fn visit_pat_ident(&mut self, p: &'ast syn::PatIdent) {
        self.record_pattern(p);
        visit::visit_pat_ident(self, p);
    }
    fn visit_local(&mut self, local: &'ast syn::Local) {
        self.visit_let(local);
    }
    fn visit_expr_for_loop(&mut self, l: &'ast syn::ExprForLoop) {
        self.visit_for(l);
    }
    fn visit_arm(&mut self, a: &'ast syn::Arm) {
        self.with_locals(|p| visit::visit_arm(p, a));
    }
    fn visit_expr_closure(&mut self, c: &'ast syn::ExprClosure) {
        self.with_locals(|p| visit::visit_expr_closure(p, c));
    }
    fn visit_expr_if(&mut self, i: &'ast syn::ExprIf) {
        self.visit_if(i);
    }
    fn visit_expr_let(&mut self, l: &'ast syn::ExprLet) {
        self.visit_condition(l);
    }
    fn visit_expr_while(&mut self, w: &'ast syn::ExprWhile) {
        self.with_locals(|p| visit::visit_expr_while(p, w));
    }
}
