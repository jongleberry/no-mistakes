use super::parse::ParsedRustFile;
use super::parse_attrs::{has_non_test_cfg, is_test_item};
use super::parse_bindings::RustNs;
use syn::visit::{self, Visit};
use syn::{
    Arm, Attribute, Block, ExprBlock, ExprClosure, ExprConst, ExprForLoop, ExprIf, ExprRepeat,
    ExprStruct, ExprWhile, GenericArgument, ImplItemConst, ImplItemFn, ImplItemType, Item,
    ItemConst, ItemEnum, ItemFn, ItemForeignMod, ItemImpl, ItemMacro, ItemMod, ItemStatic,
    ItemStruct, ItemTrait, ItemType, ItemUnion, ItemUse, Local, Macro, PatGuard, PatIdent,
    PatStruct, Path, TraitBound, TraitItemConst, TraitItemFn, TraitItemType, TypeArray, TypePath,
};

pub(super) fn collect_refs(file: &syn::File, out: &mut ParsedRustFile) {
    let mut visitor = RefVisitor {
        mod_path: Vec::new(),
        scope: Vec::new(),
        locals: Vec::new(),
        next_scope: 0,
        block_depth: 0,
        in_cfg_test: false,
        in_cfg_gated: false,
        out,
    };
    visitor.visit_file(file);
}

pub(super) struct RefVisitor<'a> {
    pub(super) mod_path: Vec<String>,
    pub(super) scope: Vec<usize>,
    pub(super) locals: Vec<Vec<(String, bool)>>,
    pub(super) next_scope: usize,
    pub(super) block_depth: usize,
    pub(super) in_cfg_test: bool,
    pub(super) in_cfg_gated: bool,
    pub(super) out: &'a mut ParsedRustFile,
}

macro_rules! cfg_test_item_visitors {
    ($($method:ident: $node:ident,)*) => {$(
        fn $method(&mut self, node: &'ast $node) {
            let (pt, pc) = (self.in_cfg_test, self.in_cfg_gated);
            if is_test_item(&node.attrs) { self.in_cfg_test = true; }
            if has_non_test_cfg(&node.attrs) { self.in_cfg_gated = true; }
            visit::$method(self, node);
            (self.in_cfg_test, self.in_cfg_gated) = (pt, pc);
        }
    )*};
}

impl<'ast> Visit<'ast> for RefVisitor<'_> {
    fn visit_attribute(&mut self, _node: &'ast Attribute) {}

    fn visit_item(&mut self, node: &'ast Item) {
        self.visit_item_binding(node);
    }

    fn visit_block(&mut self, node: &'ast Block) {
        self.next_scope += 1;
        self.block_depth += 1;
        self.scope.push(self.next_scope);
        self.locals.push(Vec::new());
        visit::visit_block(self, node);
        self.locals.pop();
        self.scope.pop();
        self.block_depth -= 1;
    }

    fn visit_expr_block(&mut self, node: &'ast ExprBlock) {
        self.visit_cfg_expr_block(node);
    }
    fn visit_local(&mut self, node: &'ast Local) {
        self.visit_local_stmt(node);
    }

    fn visit_item_fn(&mut self, node: &'ast ItemFn) {
        self.visit_fn_like(&node.attrs, &node.sig, Some(&node.block));
    }
    fn visit_impl_item_fn(&mut self, node: &'ast ImplItemFn) {
        self.visit_fn_like(&node.attrs, &node.sig, Some(&node.block));
    }
    fn visit_trait_item_fn(&mut self, node: &'ast TraitItemFn) {
        self.visit_fn_like(&node.attrs, &node.sig, node.default.as_ref());
    }

    fn visit_expr_closure(&mut self, node: &'ast ExprClosure) {
        self.visit_closure_node(node);
    }

    fn visit_pat_ident(&mut self, node: &'ast PatIdent) {
        self.record_plain_pat_ident(node);
        visit::visit_pat_ident(self, node);
    }

    fn visit_pat_guard(&mut self, node: &'ast PatGuard) {
        self.visit_with_pat(&node.pat, |this| this.visit_expr(&node.guard));
    }
    fn visit_arm(&mut self, node: &'ast Arm) {
        self.visit_with_pat(&node.pat, |this| this.visit_expr(&node.body));
    }
    fn visit_expr_for_loop(&mut self, node: &'ast ExprForLoop) {
        self.visit_expr(&node.expr);
        self.visit_with_pat(&node.pat, |this| this.visit_block(&node.body));
    }

    fn visit_expr_if(&mut self, node: &'ast ExprIf) {
        self.locals.push(Vec::new());
        self.visit_cond_expr(&node.cond);
        self.visit_block(&node.then_branch);
        self.locals.pop();
        if let Some((_, else_branch)) = &node.else_branch {
            self.visit_expr(else_branch);
        }
    }

    fn visit_expr_while(&mut self, node: &'ast ExprWhile) {
        self.locals.push(Vec::new());
        self.visit_cond_expr(&node.cond);
        self.visit_block(&node.body);
        self.locals.pop();
    }

    fn visit_expr_const(&mut self, node: &'ast ExprConst) {
        self.visit_without_locals(|this| visit::visit_expr_const(this, node));
    }

    fn visit_type_array(&mut self, node: &'ast TypeArray) {
        self.visit_type(&node.elem);
        self.visit_without_locals(|t| t.visit_expr(&node.len));
    }
    fn visit_expr_repeat(&mut self, node: &'ast ExprRepeat) {
        self.visit_expr(&node.expr);
        self.visit_without_locals(|t| t.visit_expr(&node.len));
    }
    fn visit_generic_argument(&mut self, node: &'ast GenericArgument) {
        self.visit_generic_arg(node);
    }

    fn visit_item_use(&mut self, node: &'ast ItemUse) {
        self.visit_use_in_block(node);
    }

    fn visit_item_mod(&mut self, node: &'ast ItemMod) {
        self.visit_inline_mod(node);
    }

    fn visit_item_impl(&mut self, node: &'ast ItemImpl) {
        self.with_generic_item(&node.attrs, &node.generics, |this| {
            this.visit_impl_body(node);
        });
    }

    fn visit_item_trait(&mut self, node: &'ast ItemTrait) {
        self.with_generic_item(&node.attrs, &node.generics, |this| {
            visit::visit_item_trait(this, node);
        });
    }

    cfg_test_item_visitors! {
        visit_item_const: ItemConst, visit_item_static: ItemStatic, visit_item_struct: ItemStruct,
        visit_item_enum: ItemEnum, visit_item_type: ItemType,
        visit_item_macro: ItemMacro, visit_item_union: ItemUnion, visit_item_foreign_mod: ItemForeignMod,
        visit_impl_item_const: ImplItemConst, visit_impl_item_type: ImplItemType,
        visit_trait_item_const: TraitItemConst, visit_trait_item_type: TraitItemType,
    }

    fn visit_type_path(&mut self, node: &'ast TypePath) {
        self.visit_type_path_node(node);
    }

    fn visit_trait_bound(&mut self, node: &'ast TraitBound) {
        self.visit_trait_bound_node(node);
    }

    fn visit_expr_struct(&mut self, node: &'ast ExprStruct) {
        self.visit_expr_struct_node(node);
    }

    fn visit_pat_struct(&mut self, node: &'ast PatStruct) {
        self.visit_pat_struct_node(node);
    }

    fn visit_path(&mut self, node: &'ast Path) {
        self.record_path(node, Some(RustNs::VALUE), true);
        visit::visit_path(self, node);
    }

    fn visit_macro(&mut self, node: &'ast Macro) {
        self.visit_macro_node(node);
    }
}
