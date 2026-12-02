use super::super::super::ScopeVisitor;
use super::super::append_pieces::{append_pieces, AppendPieces};
use super::{collect, partial_atom};
use crate::embedded::{first_call_argument, CallSqlFragment, CallSqlFragmentAssembly};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

/// `object.append(arg)`: the object's fragments, then the argument's, or one
/// `Opaque` marker when the argument cannot be recovered.
pub(super) fn collect_append(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    context_sql: Option<&str>,
    depth: u8,
    out: &mut Vec<CallSqlFragment>,
) {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return;
    };
    let base_ctx = partial_atom(visitor, &member.object, depth - 1);
    let effective_ctx = base_ctx.as_deref().or(context_sql);
    collect(visitor, &member.object, context_sql, None, depth - 1, out);
    let mut recovered = Vec::new();
    let single = (call.arguments.len() == 1)
        .then(|| first_call_argument(call))
        .flatten();
    if let Some(arg) = single {
        let site = Some(call.span.start);
        collect(visitor, arg, effective_ctx, site, depth - 1, &mut recovered);
    }
    if out
        .last()
        .is_some_and(|fragment| fragment.assembly == CallSqlFragmentAssembly::Opaque)
    {
        super::super::boundary::mark_unknown(&mut recovered);
    }
    match append_pieces(visitor, call.span.start, single, recovered, true) {
        AppendPieces::Opaque(marker) => out.push(marker),
        AppendPieces::Recovered(added) => out.extend(added),
    }
}
