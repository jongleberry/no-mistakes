//! `syn::visit::Visit` implementation for Rust complexity counting.

mod impl_names;
mod macros;
use impl_names::{impl_scope, qualified_receiver};
use macros::visit_macro_arguments;
pub(super) use macros::{MacroImports, ModuleReader};

use super::{impl_type_name, unwrap_paren_pat, RustComplexityCollector};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    AngleBracketedGenericArguments, Arm, BinOp, ConstParam, ExprBinary, ExprClosure, ExprConst,
    ExprForLoop, ExprIf, ExprLoop, ExprRepeat, ExprTry, ExprWhile, ImplItemFn, ItemConst, ItemEnum,
    ItemFn, ItemImpl, ItemMod, ItemStatic, ItemTrait, LocalInit, Pat, TraitItemFn, Type,
};

impl<'ast> Visit<'ast> for RustComplexityCollector<'_> {
    fn visit_item_macro(&mut self, item: &'ast syn::ItemMacro) {
        if !item.mac.path.is_ident("macro_rules") {
            visit::visit_item_macro(self, item);
        }
    }

    fn visit_macro(&mut self, invocation: &'ast syn::Macro) {
        visit_macro_arguments(self, invocation);
    }

    fn visit_block(&mut self, block: &'ast syn::Block) {
        self.macro_imports.push_block(&block.stmts);
        visit::visit_block(self, block);
        self.macro_imports.pop();
    }

    fn visit_const_param(&mut self, param: &'ast ConstParam) {
        self.with_isolated_frame(|this| visit::visit_const_param(this, param));
    }

    fn visit_item_const(&mut self, item: &'ast ItemConst) {
        self.with_isolated_frame(|this| visit::visit_item_const(this, item));
    }

    fn visit_expr_const(&mut self, expr: &'ast ExprConst) {
        self.with_isolated_frame(|this| visit::visit_expr_const(this, expr));
    }

    fn visit_item_static(&mut self, item: &'ast ItemStatic) {
        self.with_isolated_frame(|this| visit::visit_item_static(this, item));
    }

    fn visit_item_enum(&mut self, item: &'ast ItemEnum) {
        self.with_isolated_frame(|this| visit::visit_item_enum(this, item));
    }

    fn visit_type(&mut self, ty: &'ast Type) {
        self.with_isolated_frame(|this| visit::visit_type(this, ty));
    }

    fn visit_angle_bracketed_generic_arguments(
        &mut self,
        args: &'ast AngleBracketedGenericArguments,
    ) {
        self.with_isolated_frame(|this| visit::visit_angle_bracketed_generic_arguments(this, args));
    }

    fn visit_expr_repeat(&mut self, expr: &'ast ExprRepeat) {
        visit::visit_expr(self, &expr.expr);
        self.with_isolated_frame(|this| visit::visit_expr(this, &expr.len));
    }

    fn visit_item_mod(&mut self, item: &'ast ItemMod) {
        if item.content.is_some() {
            self.scope_stack.push(item.ident.to_string());
            self.macro_imports.push_module(item);
            self.with_isolated_frame(|this| visit::visit_item_mod(this, item));
            self.macro_imports.pop();
            self.scope_stack.pop();
        }
    }

    fn visit_item_impl(&mut self, item: &'ast ItemImpl) {
        let ty = impl_type_name(&item.self_ty);
        let scope = impl_scope(item, &ty);
        let qualified = qualified_receiver(&item.self_ty).filter(|full| full != &ty);
        if let Some(full) = &qualified {
            self.impl_scopes
                .push((self.scope_stack.len(), impl_scope(item, full)));
        }
        self.scope_stack.push(scope);
        self.with_isolated_frame(|this| visit::visit_item_impl(this, item));
        self.scope_stack.pop();
        if qualified.is_some() {
            self.impl_scopes.pop();
        }
    }

    fn visit_item_trait(&mut self, item: &'ast ItemTrait) {
        self.scope_stack.push(item.ident.to_string());
        self.with_isolated_frame(|this| visit::visit_item_trait(this, item));
        self.scope_stack.pop();
    }

    fn visit_item_fn(&mut self, item: &'ast ItemFn) {
        self.enter_fn_block(
            item.sig.ident.to_string(),
            item.span(),
            &item.sig,
            &item.block,
        );
    }

    fn visit_impl_item_fn(&mut self, item: &'ast ImplItemFn) {
        self.enter_fn_block(
            item.sig.ident.to_string(),
            item.span(),
            &item.sig,
            &item.block,
        );
    }

    fn visit_trait_item_fn(&mut self, item: &'ast TraitItemFn) {
        if let Some(block) = item.default.as_ref() {
            self.enter_fn_block(item.sig.ident.to_string(), item.span(), &item.sig, block);
        } else {
            self.with_isolated_frame(|this| visit::visit_signature(this, &item.sig));
        }
    }

    fn visit_expr_closure(&mut self, expr: &'ast ExprClosure) {
        let local = self.next_anonymous_name("closure");
        let name = self.scoped_name(&local);
        self.scope_stack.push(local);
        self.with_isolated_frame(|this| {
            for input in &expr.inputs {
                visit::visit_pat(this, input);
            }
            visit::visit_return_type(this, &expr.output);
        });
        self.enter_span(name, expr.span());
        visit::visit_expr(self, &expr.body);
        self.exit();
        self.scope_stack.pop();
    }

    fn visit_local_init(&mut self, init: &'ast LocalInit) {
        if init.diverge.is_some() {
            self.bump();
        }
        visit::visit_local_init(self, init);
    }

    fn visit_expr_if(&mut self, expr: &'ast ExprIf) {
        self.bump();
        visit::visit_expr_if(self, expr);
    }

    fn visit_expr_while(&mut self, expr: &'ast ExprWhile) {
        self.bump();
        visit::visit_expr_while(self, expr);
    }

    fn visit_expr_for_loop(&mut self, expr: &'ast ExprForLoop) {
        self.bump();
        visit::visit_expr_for_loop(self, expr);
    }

    fn visit_expr_loop(&mut self, expr: &'ast ExprLoop) {
        self.bump();
        visit::visit_expr_loop(self, expr);
    }

    fn visit_arm(&mut self, arm: &'ast Arm) {
        match unwrap_paren_pat(&arm.pat) {
            Pat::Wild(_) => {}
            Pat::Guard(g) => {
                if !matches!(unwrap_paren_pat(&g.pat), Pat::Wild(_)) {
                    self.bump();
                }
                self.bump();
            }
            _ => self.bump(),
        }
        visit::visit_arm(self, arm);
    }

    fn visit_expr_try(&mut self, expr: &'ast ExprTry) {
        self.bump();
        visit::visit_expr_try(self, expr);
    }

    fn visit_expr_binary(&mut self, expr: &'ast ExprBinary) {
        if matches!(expr.op, BinOp::And(_) | BinOp::Or(_)) {
            self.bump();
        }
        visit::visit_expr_binary(self, expr);
    }
}
