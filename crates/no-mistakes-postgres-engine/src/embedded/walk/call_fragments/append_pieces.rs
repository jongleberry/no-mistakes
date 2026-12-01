use super::super::ScopeVisitor;
use super::{partial, runtime_loop, MAX_PREFIX_BYTES};
use crate::embedded::{CallSqlFragment, CallSqlFragmentAssembly};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{Expression, LogicalOperator};

/// What one `append` contributes to a statement's piece list. Every path that
/// builds fragments from an `append` goes through [`append_pieces`], so an
/// argument that cannot be recovered is never silently dropped.
pub(super) enum AppendPieces {
    Recovered(Vec<CallSqlFragment>),
    /// One `Opaque` marker at the append's position. `blocks_narrowing` reads it.
    Opaque(CallSqlFragment),
}

/// `arg` is the append's single argument, or `None` for a spread or several
/// arguments. Any part of the argument that cannot be recovered (the unknown arm
/// of a conditional, either side of `||`) adds an `Opaque` marker after the
/// recovered pieces. A blank literal adds no SQL and records nothing.
pub(super) fn append_pieces(
    visitor: &ScopeVisitor<'_>,
    site: u32,
    arg: Option<&Expression<'_>>,
    mut recovered: Vec<CallSqlFragment>,
) -> AppendPieces {
    let marker = || {
        let line = byte_offset_to_line(visitor.source, site as usize);
        CallSqlFragment::opaque_marker(line, site)
    };
    let known_gap = recovered
        .iter()
        .any(|f| f.assembly == CallSqlFragmentAssembly::Opaque);
    if recovered.is_empty() {
        return match arg {
            Some(arg) if inert(visitor, arg) => AppendPieces::Recovered(recovered),
            _ => AppendPieces::Opaque(marker()),
        };
    }
    if !known_gap && arg.is_some_and(|arg| has_gap(visitor, arg)) {
        recovered.push(marker());
    }
    AppendPieces::Recovered(recovered)
}

fn has_gap(visitor: &ScopeVisitor<'_>, expr: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::ConditionalExpression(cond) => {
            has_gap(visitor, &cond.consequent) || has_gap(visitor, &cond.alternate)
        }
        Expression::LogicalExpression(logic) if logic.operator == LogicalOperator::And => {
            has_gap(visitor, &logic.right)
        }
        Expression::LogicalExpression(logic) => {
            has_gap(visitor, &logic.left) || has_gap(visitor, &logic.right)
        }
        leaf => {
            !inert(visitor, leaf) && partial::expr_fragments(visitor, leaf, None, None).is_empty()
        }
    }
}

/// The value adds no SQL: a blank literal, `null`, `undefined` or a boolean.
fn inert(visitor: &ScopeVisitor<'_>, expr: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::ConditionalExpression(cond) => {
            inert(visitor, &cond.consequent) && inert(visitor, &cond.alternate)
        }
        Expression::LogicalExpression(logic) if logic.operator == LogicalOperator::And => {
            inert(visitor, &logic.right)
        }
        Expression::LogicalExpression(logic) => {
            inert(visitor, &logic.left) && inert(visitor, &logic.right)
        }
        Expression::NullLiteral(_) | Expression::BooleanLiteral(_) => true,
        Expression::Identifier(id) => id.name == "undefined",
        leaf => runtime_loop::blank_expr(visitor, leaf),
    }
}

impl ScopeVisitor<'_> {
    /// The prefix, alternative prefixes and declaration depth an append builds on.
    pub(super) fn builder_context(
        &self,
        key: &(usize, String),
        declared_sql: Option<String>,
    ) -> (Option<String>, Vec<String>, (usize, usize)) {
        self.call_fragment_state.builders.get(key).map_or_else(
            || {
                let sql = declared_sql.filter(|sql| sql.len() <= MAX_PREFIX_BYTES);
                (sql, Vec::new(), (0, 0))
            },
            |trace| {
                let prefixes = trace.alt_prefixes.clone();
                (trace.prefix.clone(), prefixes, trace.decl_depth)
            },
        )
    }
}
