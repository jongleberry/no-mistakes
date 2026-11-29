use super::super::{EmbeddedSqlCall, EmbeddedSqlKind, EmbeddedSqlOptions};
use std::path::Path;
use syn::{spanned::Spanned, visit::Visit, Expr, ExprCall, ExprLit, ItemMod, Lit, Macro};

mod bindings;
mod callee;
mod macros;

pub(crate) fn supports(path: &Path, profile: &EmbeddedSqlOptions) -> bool {
    path.extension().is_some_and(|extension| extension == "rs")
        && profile.import_specifier == "sqlx"
        && !profile.executor_names.is_empty()
}

pub(super) fn calls(source: &str) -> syn::Result<Vec<EmbeddedSqlCall>> {
    let file = syn::parse_file(source)?;
    let mut collector = Collector {
        bindings: bindings::Bindings::collect(&file),
        module_root: true,
        calls: Vec::new(),
    };
    collector.visit_file(&file);
    Ok(collector.calls)
}

struct Collector {
    bindings: bindings::Bindings,
    module_root: bool,
    calls: Vec<EmbeddedSqlCall>,
}

impl Collector {
    fn record(&mut self, callee: String, site: &impl Spanned, literal: Option<&syn::LitStr>) {
        let span = site.span();
        let range = span.byte_range();
        self.calls.push(EmbeddedSqlCall {
            execution_range: (range.start as u32, range.end as u32),
            line: span.start().line as u32,
            callee,
            kind: if literal.is_some() {
                EmbeddedSqlKind::Inline
            } else {
                EmbeddedSqlKind::Dynamic
            },
            sql_text: literal.map(syn::LitStr::value),
            sql_source_positions: literal.map_or_else(Vec::new, positions),
            ..Default::default()
        });
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_item_mod(&mut self, module: &'ast ItemMod) {
        let outer = std::mem::replace(&mut self.module_root, false);
        syn::visit::visit_item_mod(self, module);
        self.module_root = outer;
    }

    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if let Some(path) = callee::path(&call.func) {
            if let Some(executor) = self
                .bindings
                .resolve(path, self.module_root)
                .filter(|name| function_name(name))
            {
                self.record(executor, call, call.args.first().and_then(sql_literal));
            }
        }
        syn::visit::visit_expr_call(self, call);
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        let Some(executor) = self.bindings.resolve(&invocation.path, self.module_root) else {
            return;
        };
        if let Some(sql) = macros::argument(&executor, invocation) {
            self.record(executor, invocation, sql.as_ref().and_then(sql_literal));
        }
    }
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

fn sql_literal(expression: &Expr) -> Option<&syn::LitStr> {
    match expression {
        Expr::Lit(ExprLit {
            lit: Lit::Str(literal),
            ..
        }) => Some(literal),
        Expr::Paren(expression) => sql_literal(&expression.expr),
        _ => None,
    }
}

fn positions(
    literal: &syn::LitStr,
) -> Vec<no_mistakes_postgres_engine::embedded::EmbeddedSqlSourcePosition> {
    let span = literal.span();
    let start_line = span.start().line as u32;
    let token = literal.token().to_string();
    let exact_lines =
        start_line != span.end().line as u32 && (token.starts_with('r') || !token.contains('\\'));
    literal
        .value()
        .split('\n')
        .enumerate()
        .map(
            |(index, _)| no_mistakes_postgres_engine::embedded::EmbeddedSqlSourcePosition {
                sql_line: index as u32 + 1,
                sql_column: 1,
                source_line: start_line + if exact_lines { index as u32 } else { 0 },
                source_path: None,
            },
        )
        .collect()
}
