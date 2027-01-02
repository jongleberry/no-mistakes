//! Check transformed UUID predicates against prepared column and index evidence.
mod evaluate;
use evaluate::UNOBSERVED_RUNTIME_INDEX_INVENTORY;
pub use evaluate::{Columns, UNOBSERVED_EXPRESSION_INDEX};
use no_mistakes_postgres_sql::statements::{
    SqlTransformedColumnClause as Clause, SqlTransformedColumnUseFact,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
#[cfg(test)]
mod tests;

pub const RULE_ID: &str = "postgres-no-transformed-uuid-predicates";

pub fn finding(file: &str, table: &str, use_: &SqlTransformedColumnUseFact) -> RuleFinding {
    let clause = match use_.clause {
        Clause::Where => "WHERE",
        Clause::Join => "JOIN ON",
        Clause::Having => "HAVING",
    };
    let line = use_.line.max(1);
    if use_.comparison_peer.is_some() {
        return RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.into(),
            file: file.into(),
            line,
            message: format!("{file}:{line}: {clause} compares wrapped columns from different relations; compare bare columns, use a guarded UNION ALL per key, or add a matching expression index"),
            import: None,
            target: Some("transformed-join".into()),
        };
    }
    let residual_rewrite = if use_.clause == Clause::Where
        && use_.transformation.eq_ignore_ascii_case("coalesce")
    {
        "; for a residual filter, first select rows by an indexed or primary-key equality on the same table, then apply COALESCE to those rows"
    } else {
        ""
    };
    let message = if matches!(use_.expression.as_ref(), sqlparser::ast::Expr::Cast { expr, .. } if row_constructor(expr))
    {
        format!("{file}:{line}: {clause} applies a row cast containing UUID column {table}.{}; compare the columns uncast, or use a row comparison of uncast columns, so ordinary column indexes can support the predicate", use_.column)
    } else if function_filter(use_) {
        format!("{file}:{line}: {clause} applies {} to UUID column {table}.{}; an ordinary UUID index does not index the function result. Preserve the function test and narrow rows with a bare indexed key first when possible", use_.transformation, use_.column)
    } else {
        format!("{file}:{line}: {clause} applies {} to UUID column {table}.{}; keep the UUID column bare so an ordinary column index can support the predicate. Cast the parameter to uuid, or compare the UUID column to a precomputed bound that preserves the intended semantics{residual_rewrite}", use_.transformation, use_.column)
    };
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.into(),
        file: file.into(),
        line,
        message,
        import: None,
        target: Some(format!("{table}.{}", use_.column)),
    }
}

// A version test or a multi-argument filter need not have a UUID parameter to cast.
fn function_filter(use_: &SqlTransformedColumnUseFact) -> bool {
    use sqlparser::ast::{Expr, FunctionArguments};
    let Expr::Function(function) = use_.expression.as_ref() else {
        return false;
    };
    use_.transformation
        .eq_ignore_ascii_case("uuid_extract_version")
        || (!use_.index_operand
            && !use_.transformation.eq_ignore_ascii_case("coalesce")
            && matches!(&function.args, FunctionArguments::List(args) if args.args.len() > 1))
}

fn row_constructor(expr: &sqlparser::ast::Expr) -> bool {
    use sqlparser::ast::Expr;
    match expr {
        Expr::Nested(inner) => row_constructor(inner),
        Expr::Tuple(_) => true,
        Expr::Function(function) => {
            matches!(function.name.0.as_slice(), [name] if name.as_ident().is_some_and(|name| name.quote_style.is_none() && name.value.eq_ignore_ascii_case("row")))
        }
        _ => false,
    }
}
pub fn unknown_for_reason(file: &str, line: usize, reason: &str) -> RuleFinding {
    if reason == UNOBSERVED_RUNTIME_INDEX_INVENTORY {
        return RuleFinding {
            causes: Vec::new(),
            rule: RULE_ID.into(),
            file: file.into(),
            line,
            message: format!(
                "{file}:{line}: {UNOBSERVED_RUNTIME_INDEX_INVENTORY}: cannot verify index evidence for a declared runtime-generated table; keep the UUID column bare, supply schemaCatalogPath or --connection-env evidence for the generated table, or set unanalyzableSql: ignore"
            ),
            import: None,
            target: Some("unanalyzable".into()),
            uncovered_lines: Vec::new(),
        };
    }
    unknown(file, line)
}
/// SQL whose text or columns are unknown.
pub fn unknown(file: &str, line: usize) -> RuleFinding {
    unanalyzable(file, line, "cannot determine whether this predicate transforms a UUID column; use statically recoverable SQL and an unambiguous catalog-backed column reference")
}
/// SQL whose text is known but does not parse.
pub fn unparsed(file: &str, line: usize) -> RuleFinding {
    unanalyzable(file, line, "SQL could not be parsed, so a predicate that transforms a UUID column cannot be ruled out; rewrite it as parseable SQL")
}
fn unanalyzable(file: &str, line: usize, problem: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.into(),
        file: file.into(),
        line,
        message: format!("{file}:{line}: {problem}, or set unanalyzableSql: ignore"),
        import: None,
        target: Some("unanalyzable".into()),
        uncovered_lines: Vec::new(),
    }
}

pub mod low;
mod options;
pub use options::{compile_options, CompiledOptions, Options};
pub mod raw_advice;
pub mod sites;
