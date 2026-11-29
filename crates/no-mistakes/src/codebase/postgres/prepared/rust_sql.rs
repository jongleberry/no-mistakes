use super::super::{EmbeddedSqlCall, EmbeddedSqlKind, EmbeddedSqlOptions};
use std::path::Path;
use syn::{spanned::Spanned, visit::Visit, Expr, ExprCall, ExprLit, ExprPath, Lit};

pub(crate) fn supports(path: &Path, profile: &EmbeddedSqlOptions) -> bool {
    path.extension().is_some_and(|extension| extension == "rs")
        && profile.import_specifier == "sqlx"
        && !profile.executor_names.is_empty()
}

pub(super) fn calls(source: &str) -> Vec<EmbeddedSqlCall> {
    let Ok(file) = syn::parse_file(source) else {
        return Vec::new();
    };
    let mut collector = Collector(Vec::new());
    collector.visit_file(&file);
    collector.0
}

struct Collector(Vec<EmbeddedSqlCall>);

impl<'ast> Visit<'ast> for Collector {
    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if let Some(executor) = executor(&call.func) {
            let literal = call.args.first().and_then(sql_literal);
            let start = call.func.span().start();
            let span = call.span().byte_range();
            self.0.push(EmbeddedSqlCall {
                execution_range: (span.start as u32, span.end as u32),
                line: start.line as u32,
                callee: executor,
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
        syn::visit::visit_expr_call(self, call);
    }
}

fn executor(expression: &Expr) -> Option<String> {
    let Expr::Path(ExprPath {
        qself: None, path, ..
    }) = expression
    else {
        return None;
    };
    // A leading :: selects an external crate in Rust 2018 and later.
    let mut segments = path.segments.iter();
    let crate_name = segments.next()?;
    let executor = segments.next()?;
    if path.leading_colon.is_none() || crate_name.ident != "sqlx" || segments.next().is_some() {
        return None;
    }
    let name = executor.ident.to_string();
    matches!(
        name.as_str(),
        "query"
            | "query_as"
            | "query_scalar"
            | "query_with"
            | "query_as_with"
            | "query_scalar_with"
            | "raw_sql"
    )
    .then_some(name)
}

fn sql_literal(expression: &Expr) -> Option<&syn::LitStr> {
    match expression {
        Expr::Lit(ExprLit {
            lit: Lit::Str(literal),
            ..
        }) => {
            let token = literal.token().to_string();
            // A cooked multiline string can mix logical and physical newlines.
            (token.starts_with('r') || !token.contains('\n') || !token.contains('\\'))
                .then_some(literal)
        }
        Expr::Paren(expression) => sql_literal(&expression.expr),
        _ => None,
    }
}

fn positions(
    literal: &syn::LitStr,
) -> Vec<no_mistakes_postgres_engine::embedded::EmbeddedSqlSourcePosition> {
    let span = literal.span();
    let start_line = span.start().line as u32;
    let single_line = start_line == span.end().line as u32;
    literal
        .value()
        .split('\n')
        .enumerate()
        .map(
            |(index, _)| no_mistakes_postgres_engine::embedded::EmbeddedSqlSourcePosition {
                sql_line: index as u32 + 1,
                sql_column: 1,
                source_line: start_line + if single_line { 0 } else { index as u32 },
                source_path: None,
            },
        )
        .collect()
}
