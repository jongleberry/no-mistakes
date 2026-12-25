//! Gaps at the uses of a transaction in the function that opens it.
//!
//! The same body walk that summarizes a helper receiving a transaction runs over
//! the whole file with each opened transaction tracked like a parameter, so an
//! unrecognized use is a gap in both places.

use super::super::ScopeVisitor;
use super::body::{BodyWalker, ModuleContext, ScopeBinding, TrackedBinding};
use super::{
    ExecutorOrigin, InventoryEffect, InventoryHelper, InventoryHelperInvocation, InventoryHelpers,
};
use crate::embedded::EmbeddedSqlCall;
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use oxc_ast::ast::{BindingPattern, Program, StaticMemberExpression};

/// Transaction controls, which run no statement of the caller's.
const CONTROLS: [&str; 3] = ["commit", "rollback", "release"];

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn record_opened_transaction_gaps<'a>(
        &mut self,
        program: &'a Program<'a>,
    ) {
        if !self.executor_options.track_transaction_helpers || self.scoped.transactions.is_empty() {
            return;
        }
        // A transaction-typed parameter belongs to a helper, which its callers summarize.
        let opened: FxHashSet<u32> = self
            .scoped
            .transactions
            .values()
            .flatten()
            .map(|span| span.start)
            .filter(|start| {
                self.scoped.transaction_callbacks.contains(start)
                    || !self.scoped.transaction_parameters.contains(start)
            })
            .collect();
        // Only `UnreadUse` effects depend on dropped results, and none is a gap.
        let unused_results = FxHashSet::default();
        // The same tables as a helper summary, so what is quiet there is quiet here.
        let openers = super::library_statements::openers(program, self.executor_options);
        let ctx = ModuleContext {
            openers: &openers,
            library_statements: &self.inventory_helpers.library_statements,
            value_uses: &self.inventory_helpers.value_uses,
            executor_bindings: self.bindings,
            imported_namespaces: &self.constant_namespaces,
            library: &self.inventory_helpers.library,
            opened: &opened,
            unused_results: &unused_results,
            sql_names: &self.inventory_helpers.sql_names,
        };
        let mut scratch = InventoryHelpers::default();
        let mut walker = BodyWalker {
            ctx: &ctx,
            out: &mut scratch,
            helper: InventoryHelper::default(),
            scopes: vec![FxHashMap::default()],
            own_scope_index: 0,
            rest_name: None,
            nested_fn_depth: 0,
        };
        walker.walk_statements(&program.body);
        let effects = walker.helper.effects;
        // Spans that already have a call or a helper invocation to report from.
        let mut recorded: FxHashSet<(u32, u32)> = self
            .inventory_helper_invocations
            .iter()
            .map(|invocation| invocation.span)
            .chain(self.call_spans.iter().copied())
            .chain(self.pending_spans.values().copied())
            .collect();
        for effect in effects {
            let Some(span) = gap_span(&effect) else {
                continue;
            };
            if recorded.insert(span) {
                self.push_opened_gap(span);
            }
        }
    }

    // An invocation with no callee and no slot resolves to a gap at its span.
    fn push_opened_gap(&mut self, span: (u32, u32)) {
        let owner = self
            .scoped
            .transactions
            .values()
            .flatten()
            .filter(|scope| scope.start <= span.0 && span.0 < scope.end)
            .map(|scope| scope.start)
            .max();
        let relative_owners = self
            .provisional
            .iter()
            .find(|pending| Some(pending.start) == owner)
            .map_or_else(Vec::new, |pending| pending.owners.clone());
        self.inventory_helper_invocations
            .push(InventoryHelperInvocation {
                callee: None,
                slot: None,
                relative_owners,
                call: EmbeddedSqlCall {
                    transaction_id: owner,
                    line: byte_offset_to_line(self.source, span.0 as usize),
                    ..Default::default()
                },
                span,
                sql: Default::default(),
            });
    }
}

// A forwarded transaction is already recorded at the call site, but its `query`
// and `client` members may not be. Other properties, such as `tx.id`, are data.
fn gap_span(effect: &InventoryEffect) -> Option<(u32, u32)> {
    match effect {
        InventoryEffect::Unresolved { origin, call_span }
        | InventoryEffect::UnreadUse {
            origin,
            call_span,
            value: true,
            ..
        } => property(origin).is_none_or(runs_sql).then_some(*call_span),
        InventoryEffect::ForwardCall {
            origin, call_span, ..
        } => property(origin).is_some_and(runs_sql).then_some(*call_span),
        InventoryEffect::DirectSql {
            origin: ExecutorOrigin::ParamProp(_, property),
            call_span,
        } => (property != "query" && !CONTROLS.contains(&property.as_str())).then_some(*call_span),
        _ => None,
    }
}

/// The property of the transaction that `origin` reads, `None` for the whole.
fn property(origin: &ExecutorOrigin) -> Option<&str> {
    match origin {
        ExecutorOrigin::ParamProp(_, property)
        | ExecutorOrigin::ParamUnmodeled(_, Some(property)) => Some(property),
        _ => None,
    }
}

fn runs_sql(property: &str) -> bool {
    matches!(property, "query" | "client")
}

impl BodyWalker<'_, '_> {
    /// Track `pattern` when it declares a transaction opened in this file.
    pub(super) fn bind_opened(&mut self, pattern: &BindingPattern<'_>) -> bool {
        let BindingPattern::BindingIdentifier(id) = pattern else {
            return false;
        };
        if !self.ctx.opened.contains(&id.span.start) {
            return false;
        }
        self.bind_in_scope(
            id.name.to_string(),
            ScopeBinding::Tracked(TrackedBinding {
                origin: ExecutorOrigin::Param(0),
                callable_only: false,
            }),
        );
        true
    }

    /// The transaction behind `options.tx`, so that reading it from an options
    /// object in the opening file is a use of `tx` and not of the whole object.
    pub(super) fn opened_option_field(
        &self,
        member: &StaticMemberExpression<'_>,
    ) -> Option<TrackedBinding> {
        if self.ctx.opened.is_empty() {
            return None;
        }
        let oxc_ast::ast::Expression::Identifier(object) = &member.object else {
            return None;
        };
        let Some(ScopeBinding::Options(built)) = self.lookup_binding(object.name.as_str()) else {
            return None;
        };
        built
            .fields
            .iter()
            .find(|(key, _)| key == member.property.name.as_str())
            .map(|(_, binding)| binding.clone())
    }
}
