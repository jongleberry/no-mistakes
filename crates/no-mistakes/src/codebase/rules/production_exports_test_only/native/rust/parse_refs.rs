use super::parse::{ParsedRustFile, RustItemBinding};
use super::parse_attrs::{collect_use_tree, has_cfg_test, is_test_item};
use super::parse_bindings::{collect_pat_bindings, item_binding_names, item_is_test, scan_tokens};
use syn::visit::{self, Visit};
use syn::{
    Arm, Block, ExprClosure, ExprForLoop, ExprIf, ExprWhile, ImplItemConst, ImplItemFn,
    ImplItemType, Item, ItemConst, ItemEnum, ItemFn, ItemForeignMod, ItemImpl, ItemMacro, ItemMod,
    ItemStatic, ItemStruct, ItemTrait, ItemType, ItemUnion, ItemUse, Local, Macro, Path,
    TraitItemConst, TraitItemFn, TraitItemType, TypePath,
};

pub(super) fn collect_refs(file: &syn::File, out: &mut ParsedRustFile) {
    let mut visitor = RefVisitor {
        mod_path: Vec::new(),
        scope: Vec::new(),
        locals: Vec::new(),
        next_scope: 0,
        in_cfg_test: false,
        out,
    };
    visitor.visit_file(file);
}

pub(super) struct RefVisitor<'a> {
    pub(super) mod_path: Vec<String>,
    pub(super) scope: Vec<usize>,
    pub(super) locals: Vec<Vec<String>>,
    pub(super) next_scope: usize,
    pub(super) in_cfg_test: bool,
    pub(super) out: &'a mut ParsedRustFile,
}

macro_rules! cfg_test_item_visitors {
    ($($method:ident: $node:ident,)*) => {$(
        fn $method(&mut self, node: &'ast $node) {
            let prev = self.in_cfg_test;
            if is_test_item(&node.attrs) { self.in_cfg_test = true; }
            visit::$method(self, node);
            self.in_cfg_test = prev;
        }
    )*};
}

impl<'ast> Visit<'ast> for RefVisitor<'_> {
    fn visit_item(&mut self, node: &'ast Item) {
        let in_test = self.in_cfg_test || item_is_test(node);
        for name in item_binding_names(node) {
            self.out.item_bindings.push(RustItemBinding {
                mod_path: self.mod_path.clone(), scope: self.scope.clone(), name, in_cfg_test: in_test,
            });
        }
        let saved_locals = std::mem::take(&mut self.locals);
        visit::visit_item(self, node);
        self.locals = saved_locals;
    }

    fn visit_block(&mut self, node: &'ast Block) {
        self.next_scope += 1;
        self.scope.push(self.next_scope);
        self.locals.push(Vec::new());
        visit::visit_block(self, node);
        self.locals.pop();
        self.scope.pop();
    }

    fn visit_local(&mut self, node: &'ast Local) {
        for attr in &node.attrs { self.visit_attribute(attr); }
        if let Some(init) = &node.init {
            self.visit_expr(&init.expr);
            if let Some((_, diverge)) = &init.diverge { self.visit_expr(diverge); }
        }
        self.visit_pat(&node.pat);
        if let Some(frame) = self.locals.last_mut() { collect_pat_bindings(&node.pat, frame); }
    }

    fn visit_item_fn(&mut self, node: &'ast ItemFn) { self.visit_fn_like(&node.attrs, &node.sig, Some(&node.block)); }
    fn visit_impl_item_fn(&mut self, node: &'ast ImplItemFn) { self.visit_fn_like(&node.attrs, &node.sig, Some(&node.block)); }
    fn visit_trait_item_fn(&mut self, node: &'ast TraitItemFn) { self.visit_fn_like(&node.attrs, &node.sig, node.default.as_ref()); }

    fn visit_expr_closure(&mut self, node: &'ast ExprClosure) {
        for attr in &node.attrs { self.visit_attribute(attr); }
        if let Some(lt) = &node.lifetimes { self.visit_bound_lifetimes(lt); }
        let mut params = Vec::new();
        for pat in &node.inputs { self.visit_pat(pat); collect_pat_bindings(pat, &mut params); }
        self.visit_return_type(&node.output);
        self.locals.push(params);
        self.visit_expr(&node.body);
        self.locals.pop();
    }

    fn visit_arm(&mut self, node: &'ast Arm) {
        for attr in &node.attrs { self.visit_attribute(attr); }
        self.visit_pat(&node.pat);
        let mut bindings = Vec::new();
        collect_pat_bindings(&node.pat, &mut bindings);
        self.locals.push(bindings);
        self.visit_expr(&node.body);
        self.locals.pop();
    }

    fn visit_expr_for_loop(&mut self, node: &'ast ExprForLoop) {
        for attr in &node.attrs { self.visit_attribute(attr); }
        if let Some(label) = &node.label { self.visit_label(label); }
        self.visit_expr(&node.expr);
        self.visit_pat(&node.pat);
        let mut bindings = Vec::new();
        collect_pat_bindings(&node.pat, &mut bindings);
        self.locals.push(bindings);
        self.visit_block(&node.body);
        self.locals.pop();
    }

    fn visit_expr_if(&mut self, node: &'ast ExprIf) {
        for attr in &node.attrs { self.visit_attribute(attr); }
        self.locals.push(Vec::new());
        self.visit_cond_expr(&node.cond);
        self.visit_block(&node.then_branch);
        self.locals.pop();
        if let Some((_, else_branch)) = &node.else_branch { self.visit_expr(else_branch); }
    }

    fn visit_expr_while(&mut self, node: &'ast ExprWhile) {
        for attr in &node.attrs { self.visit_attribute(attr); }
        if let Some(label) = &node.label { self.visit_label(label); }
        self.locals.push(Vec::new());
        self.visit_cond_expr(&node.cond);
        self.visit_block(&node.body);
        self.locals.pop();
    }

    fn visit_item_use(&mut self, node: &'ast ItemUse) {
        if self.scope.is_empty() { return; }
        let in_test = self.in_cfg_test || has_cfg_test(&node.attrs);
        let mut prefix = Vec::new();
        collect_use_tree(&node.tree, &self.mod_path, &self.scope, &mut prefix, false, in_test, self.out);
    }

    fn visit_item_mod(&mut self, node: &'ast ItemMod) {
        let prev_test = self.in_cfg_test;
        if has_cfg_test(&node.attrs) { self.in_cfg_test = true; }
        if let Some((_, items)) = &node.content {
            let saved_scope = std::mem::take(&mut self.scope);
            self.mod_path.push(node.ident.to_string());
            for item in items { self.visit_item(item); }
            self.mod_path.pop();
            self.scope = saved_scope;
        }
        self.in_cfg_test = prev_test;
    }

    cfg_test_item_visitors! {
        visit_item_impl: ItemImpl, visit_item_const: ItemConst, visit_item_static: ItemStatic,
        visit_item_struct: ItemStruct, visit_item_enum: ItemEnum, visit_item_trait: ItemTrait,
        visit_item_type: ItemType, visit_item_macro: ItemMacro, visit_item_union: ItemUnion,
        visit_item_foreign_mod: ItemForeignMod, visit_impl_item_const: ImplItemConst,
        visit_impl_item_type: ImplItemType, visit_trait_item_const: TraitItemConst,
        visit_trait_item_type: TraitItemType,
    }

    fn visit_type_path(&mut self, node: &'ast TypePath) {
        if let Some(qself) = &node.qself { self.visit_qself(qself); }
        self.record_path(&node.path, false);
        for seg in &node.path.segments { self.visit_path_arguments(&seg.arguments); }
    }

    fn visit_path(&mut self, node: &'ast Path) {
        self.record_path(node, true);
        visit::visit_path(self, node);
    }

    fn visit_macro(&mut self, node: &'ast Macro) {
        if node.path.is_ident("include") && !self.in_cfg_test {
            let line = node.path.segments.first().map_or(1, |s| s.ident.span().start().line.max(1));
            self.out.unanalyzable.push((
                line,
                "Rust include!() macro prevents static proof of production consumers".to_owned(),
            ));
        }
        scan_tokens(node.tokens.clone(), &self.mod_path, &self.scope, &self.locals, self.in_cfg_test, self.out);
        visit::visit_macro(self, node);
    }
}
