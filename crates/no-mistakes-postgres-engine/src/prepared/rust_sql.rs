use super::super::{EmbeddedSqlCall, EmbeddedSqlKind, EmbeddedSqlOptions};
use std::path::Path;
use syn::{
    ext::IdentExt, spanned::Spanned, visit::Visit, ExprCall, ExprClosure, ImplItemFn, ItemFn,
    ItemImpl, ItemMod, ItemTrait, Macro, Path as RustPath, TraitItemFn,
};

mod bindings;
pub mod call_sites;
mod callee;
mod execute;
mod literals;
mod macros;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod execution_callee_tests;
#[cfg(test)]
mod text_alternative_opaque_tests;
#[cfg(test)]
mod text_alternative_tests;
#[cfg(test)]
mod text_builder_tests;
#[cfg(test)]
mod text_composition_tests;
#[cfg(test)]
mod text_format_opaque_tests;
#[cfg(test)]
mod text_format_tests;
#[cfg(test)]
mod text_incomplete_tests;
#[cfg(test)]
mod text_input_type_tests;
#[cfg(test)]
mod text_parameter_copy_tests;
#[cfg(test)]
mod text_mutation_tests;
#[cfg(test)]
mod text_origin_tests;

pub fn supports(path: &Path, profile: &EmbeddedSqlOptions) -> bool {
    path.extension().is_some_and(|extension| extension == "rs")
        && profile.import_specifier == "sqlx"
        && !profile.executor_names.is_empty()
}

pub fn calls(source: &str) -> syn::Result<Vec<EmbeddedSqlCall>> {
    parsed_calls(&syn::parse_file(source)?)
}

pub fn parsed_calls(file: &syn::File) -> syn::Result<Vec<EmbeddedSqlCall>> {
    Ok(parsed_file(file)?.calls)
}

/// Calls exactly as collected on every execution path, plus the per-execution
/// rendered text and identifier origins read only by the unbounded-identifier rule.
pub fn parsed_file(file: &syn::File) -> syn::Result<RustSqlFile> {
    let mut collector = Collector {
        bindings: bindings::Bindings::collect(&file.items),
        locals: Vec::new(),
        calls: Vec::new(),
    };
    collector.visit_file(file);
    let executions = {
        let mut attached = execute::attach(file, &mut collector.calls);
        std::mem::take(&mut attached.executions)
    };
    Ok(RustSqlFile {
        calls: collector.calls,
        executions,
    })
}

pub struct RustSqlFile {
    pub calls: Vec<EmbeddedSqlCall>,
    pub executions: Vec<crate::RustSqlExecution>,
}

struct Collector {
    bindings: bindings::Bindings,
    locals: Vec<bindings::Bindings>,
    calls: Vec<EmbeddedSqlCall>,
}

impl Collector {
    fn resolve(&self, path: &RustPath, is_macro: bool) -> Option<String> {
        resolve(&self.bindings, &self.locals, path, is_macro)
    }

    fn in_scope(&mut self, bindings: bindings::Bindings, visit: impl FnOnce(&mut Self)) {
        self.locals.push(bindings);
        visit(self);
        self.locals.pop();
    }

    fn record(
        &mut self,
        callee: String,
        site: &impl Spanned,
        literal: Option<super::literal_sql::LiteralSql>,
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
                    call.args
                        .first()
                        .and_then(|expr| literals::parse(expr, false)),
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

fn resolve(
    bindings: &bindings::Bindings,
    locals: &[bindings::Bindings],
    path: &RustPath,
    is_macro: bool,
) -> Option<String> {
    let first = path.segments.first()?.ident.unraw().to_string();
    if path.leading_colon.is_none() && locals.iter().any(|scope| scope.shadows(&first)) {
        return None;
    }
    bindings.resolve(path, is_macro)
}

fn function_name(name: &str) -> bool {
    matches!(
        name,
        "query"
            | "query_as"
            | "query_scalar"
            | "query_with"
            | "query_as_with"
            | "query_scalar_with"
            | "raw_sql"
    )
}
