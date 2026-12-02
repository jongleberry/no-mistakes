use super::super::calls::chain;
use super::super::ScopeVisitor;
use super::append_pieces::{append_pieces, AppendPieces};
use super::relation_slot;
use super::BuilderTrace;
use crate::embedded::helpers::sentinel;
use crate::embedded::{first_call_argument, CallSqlFragment};
use crate::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

pub(super) fn inline_append_fragments(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    covered_sites: &FxHashSet<u32>,
    has_variants: bool,
) -> Option<Vec<CallSqlFragment>> {
    let (root, links) = append_root_and_links(call)?;
    let scope_index = visitor.lookup_scope(&root)?;
    let key = (scope_index, root);
    let trace = visitor.call_fragment_state.builders.get(&key);
    let mut out: Vec<CallSqlFragment> = trace
        .map(|t| {
            t.fragments
                .iter()
                .filter(|fragment| {
                    let covered = fragment
                        .append_site
                        .is_some_and(|site| covered_sites.contains(&site));
                    let duplicate_init = fragment.append_site.is_none() && has_variants;
                    !covered && !duplicate_init
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let mut state = BuilderTrace {
        prefix: trace.map_or_else(
            || {
                visitor
                    .scopes
                    .get(scope_index)
                    .and_then(|scope| scope.get(&key.1))
                    .and_then(|binding| binding.sql.as_ref())
                    .filter(|sql| sql.len() <= super::MAX_PREFIX_BYTES)
                    .cloned()
            },
            |trace| trace.prefix.clone(),
        ),
        alt_prefixes: trace.map(|t| t.alt_prefixes.clone()).unwrap_or_default(),
        opaque_end: trace.is_some_and(|trace| trace.opaque_end),
        fragments: Vec::new(),
        decl_depth: (0, 0),
    };
    for link in links {
        if covered_sites.contains(&link.span.start) {
            continue;
        }
        let arg = (link.arguments.len() == 1)
            .then(|| first_call_argument(link))
            .flatten();
        if arg.is_some_and(|arg| relation_slot::push(visitor, &mut state, arg, link, &mut out)) {
            continue;
        }
        let recovered = arg.map_or_else(Vec::new, |arg| {
            super::inline::expand_with_context(
                visitor,
                arg,
                state.prefix.as_deref(),
                &state.alt_prefixes,
                link.span.start,
                true,
            )
        });
        let mut added = match append_pieces(visitor, link.span.start, arg, recovered, true) {
            AppendPieces::Opaque(marker) => {
                state.opaque_end = true;
                out.push(marker);
                continue;
            }
            AppendPieces::Recovered(added) => added,
        };
        super::boundary::update(&mut state, &mut added, true);
        out.extend(added);
    }
    Some(out)
}

pub(super) fn append_root_and_links<'a>(
    call: &'a CallExpression<'a>,
) -> Option<(String, Vec<&'a CallExpression<'a>>)> {
    if let Some(fluent) = chain(call) {
        return Some((fluent.root, fluent.links));
    }
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if member.property.name != "append" || member.optional || call.optional {
        return None;
    }
    let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) else {
        return None;
    };
    Some((id.name.to_string(), vec![call]))
}

pub(super) fn try_copy_builder_init(
    visitor: &mut ScopeVisitor<'_>,
    scope_index: usize,
    name: &str,
    init: &Expression<'_>,
) -> bool {
    let init = unwrap_ts_wrappers(init);
    if let Expression::Identifier(src) = init {
        if let Some(mut trace) = visitor
            .lookup_scope(src.name.as_str())
            .and_then(|s| {
                visitor
                    .call_fragment_state
                    .builders
                    .get(&(s, src.name.to_string()))
            })
            .cloned()
        {
            trace.decl_depth = (visitor.control_depth, visitor.loop_depth);
            visitor
                .call_fragment_state
                .builders
                .insert((scope_index, name.to_string()), trace);
            return true;
        }
    }
    if let Expression::CallExpression(call) = init {
        if let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) {
            let key = visitor.plain_key(callee.name.as_str());
            if let Some(mut returned) = visitor
                .call_fragment_state
                .function_returns
                .get(&key)
                .cloned()
            {
                returned.decl_depth = (visitor.control_depth, visitor.loop_depth);
                visitor
                    .call_fragment_state
                    .builders
                    .insert((scope_index, name.to_string()), returned);
                return true;
            }
        }
    }
    false
}

pub(super) fn call_has_sentinel(recovered: &crate::embedded::EmbeddedSqlCall) -> bool {
    recovered
        .sql_text
        .as_deref()
        .is_some_and(sentinel::contains)
        || recovered
            .variants
            .iter()
            .any(|v| sentinel::contains(&v.sql_text))
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn refresh_builder_alias(
        &mut self,
        name: &str,
        init: &Expression<'_>,
    ) {
        if self.head_calls_only {
            return;
        }
        if let Some(scope_index) = self.lookup_scope(name) {
            try_copy_builder_init(self, scope_index, name, init);
        }
    }
}
