use super::super::ScopeVisitor;
use super::{partial, runtime_loop, MAX_PREFIX_BYTES};
use crate::embedded::{CallSqlFragment, CallSqlFragmentAssembly, ParamAppendOwner};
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
    inert_primitives: bool,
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
            Some(arg) if runtime_loop::blank_expr(visitor, arg, inert_primitives) => {
                AppendPieces::Recovered(recovered)
            }
            _ => AppendPieces::Opaque(marker()),
        };
    }
    if !known_gap && arg.is_some_and(|arg| has_gap(visitor, arg, inert_primitives)) {
        recovered.push(marker());
    }
    AppendPieces::Recovered(recovered)
}

fn has_gap(visitor: &ScopeVisitor<'_>, expr: &Expression<'_>, inert: bool) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::ConditionalExpression(cond) => {
            has_gap(visitor, &cond.consequent, inert) || has_gap(visitor, &cond.alternate, inert)
        }
        Expression::LogicalExpression(logic) if logic.operator == LogicalOperator::And => {
            has_gap(visitor, &logic.right, inert)
        }
        Expression::LogicalExpression(logic) => {
            has_gap(visitor, &logic.left, inert) || has_gap(visitor, &logic.right, inert)
        }
        leaf => {
            !runtime_loop::blank_expr(visitor, leaf, inert)
                && partial::expr_fragments(visitor, leaf, None, None).is_empty()
        }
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

/// Records what a helper appends to its builder parameter, tagged with the
/// helper and builder parameter so the rule reads one builder's pieces together. An unrecoverable append is
/// kept too: it stops narrowing unless it sits in a select list.
pub(super) fn note_param_pieces(
    visitor: &mut ScopeVisitor<'_>,
    receiver: &str,
    mut pieces: Vec<CallSqlFragment>,
) {
    let function = visitor.member_query_proof.function_ids.last().copied();
    let owners = &mut visitor.call_fragment_state.param_owners;
    let next = owners.len() as u32 + 1;
    let id = *owners
        .entry((function, receiver.to_string()))
        .or_insert(next);
    let owner = ParamAppendOwner {
        id,
        branches: visitor
            .call_fragment_state
            .param_append_branches
            .iter()
            .filter(|(owner, _, _)| *owner == function)
            .map(|&(_, id, arm)| (id, arm))
            .collect(),
    };
    for piece in &mut pieces {
        piece.append_owner = Some(owner.clone());
    }
    visitor.call_fragment_state.param_appends.extend(pieces);
}
