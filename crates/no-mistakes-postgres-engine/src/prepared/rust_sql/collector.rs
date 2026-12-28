use super::{callee, function_name, literals, macros, resolve};
use crate::prepared::rust_sql::bindings;
use crate::{EmbeddedSqlCall, EmbeddedSqlKind};
use syn::Path as RustPath;
use syn::{
    spanned::Spanned, visit::Visit, ExprCall, ExprClosure, ImplItemFn, ItemFn, ItemImpl, ItemMod,
    ItemTrait, Macro, TraitItemFn,
};

pub(super) struct Collector {
    pub(super) bindings: bindings::Bindings,
    pub(super) locals: Vec<bindings::Bindings>,
    pub(super) calls: Vec<EmbeddedSqlCall>,
}

impl Collector {
    pub(super) fn resolve(&self, path: &RustPath, is_macro: bool) -> Option<String> {
        resolve(&self.bindings, &self.locals, path, is_macro)
    }

    fn in_scope(&mut self, bindings: bindings::Bindings, visit: impl FnOnce(&mut Self)) {
        self.locals.push(bindings);
        visit(self);
        self.locals.pop();
    }

    pub(super) fn record(
        &mut self,
        callee: String,
        site: &impl Spanned,
        literal: Option<super::super::literal_sql::LiteralSql>,
    ) {
        let span = site.span();
        let range = span.byte_range();
        let (sql_text, sql_source_positions) = literal
            .map(|literal| (Some(literal.text), literal.positions))
            .unwrap_or_default();
        self.calls.push(EmbeddedSqlCall {
            origin_range: (range.start as u32, range.end as u32),
            execution_range: (range.start as u32, range.end as u32),
            line: span.start().line as u32,
            callee,
            kind: if sql_text.is_some() {
                EmbeddedSqlKind::Inline
            } else {
                EmbeddedSqlKind::Dynamic
            },
            sql_text,
            sql_source_positions,
            ..Default::default()
        });
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_item_mod(&mut self, module: &'ast ItemMod) {
        let Some((_, items)) = &module.content else {
            return;
        };
        let nested = self.bindings.nested(items, &self.locals);
        let outer = std::mem::replace(&mut self.bindings, nested);
        let locals = std::mem::take(&mut self.locals);
        syn::visit::visit_item_mod(self, module);
        self.locals = locals;
        self.bindings = outer;
    }

    fn visit_item_fn(&mut self, item: &'ast ItemFn) {
        self.in_scope(
            bindings::Bindings::function(&item.sig, &item.block),
            |visitor| {
                syn::visit::visit_item_fn(visitor, item);
            },
        );
    }

    fn visit_item_impl(&mut self, item: &'ast ItemImpl) {
        self.in_scope(bindings::Bindings::generics(&item.generics), |visitor| {
            syn::visit::visit_item_impl(visitor, item);
        });
    }

    fn visit_item_trait(&mut self, item: &'ast ItemTrait) {
        self.in_scope(bindings::Bindings::generics(&item.generics), |visitor| {
            syn::visit::visit_item_trait(visitor, item);
        });
    }

    fn visit_impl_item_fn(&mut self, item: &'ast ImplItemFn) {
        self.in_scope(
            bindings::Bindings::function(&item.sig, &item.block),
            |visitor| {
                syn::visit::visit_impl_item_fn(visitor, item);
            },
        );
    }

    fn visit_trait_item_fn(&mut self, item: &'ast TraitItemFn) {
        if let Some(body) = &item.default {
            self.in_scope(bindings::Bindings::function(&item.sig, body), |visitor| {
                syn::visit::visit_trait_item_fn(visitor, item);
            });
        }
    }

    fn visit_expr_closure(&mut self, closure: &'ast ExprClosure) {
        self.in_scope(bindings::Bindings::closure(closure), |visitor| {
            syn::visit::visit_expr_closure(visitor, closure);
        });
    }

    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if let Some(path) = callee::path(&call.func) {
            if let Some(executor) = self.resolve(path, false).filter(|name| function_name(name)) {
                self.record(
                    executor,
                    call,
                    call.args.first().and_then(|expr| {
                        literals::parse(expr, false).or_else(|| self.locals.last()?.local_sql(expr))
                    }),
                );
            }
        }
        syn::visit::visit_expr_call(self, call);
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        if let Some((executor, sql)) = self
            .resolve(&invocation.path, true)
            .and_then(|name| macros::argument(&name, invocation).map(|sql| (name, sql)))
        {
            self.record(
                executor,
                invocation,
                sql.as_ref().and_then(|expr| literals::parse(expr, true)),
            );
        } else {
            macros::visit_inputs(self, invocation);
        }
    }
}
