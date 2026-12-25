//! Gaps at the uses of a transaction in the function that opens it.
//!
//! The same body walk that summarizes a helper receiving a transaction runs over
//! the whole file with each opened transaction tracked like a parameter, so an
//! unrecognized use is a gap in both places.

use super::super::ScopeVisitor;
use super::body::{BodyWalker, ModuleContext, ScopeBinding, TrackedBinding};
use super::opened_calls::option_call;
use super::{ExecutorOrigin, InventoryEffect, InventoryHelper, InventoryHelpers};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, Program, StaticMemberExpression};
use oxc_span::Span;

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
        let derived = super::opened_derived::derived_names(program, &opened);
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
            module_objects: &self.inventory_helpers.module_objects,
            object_changes: &self.inventory_helpers.object_changes,
            derived: &derived,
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
        self.leave_slots(&scratch.left_slots);
        let listed: FxHashSet<(u32, u32)> = self
            .call_spans
            .iter()
            .chain(self.pending_spans.values())
            .copied()
            .collect();
        // Spans that already have a call or a helper invocation to report from.
        let mut recorded = listed.clone();
        recorded.extend(self.inventory_helper_invocations.iter().map(|i| i.span));
        let mut followed = FxHashSet::default();
        for effect in effects {
            let sql = super::opened_sql::followed(&effect, &scratch.opened_sql);
            if let Some((span, gap, callee, slot)) = sql {
                let statement = matches!(callee, super::HelperCallee::Statement(_));
                let known = if statement { &listed } else { &recorded };
                if !known.contains(&span) && followed.insert((span, slot.clone())) {
                    self.push_opened(span, gap, Some(callee), Some(slot));
                }
            } else if let Some((span, gap, callee, slot)) = option_call(&effect) {
                if !listed.contains(&span) && !self.records_slot(span, slot, gap) {
                    recorded.insert(span);
                    self.push_opened(span, gap, callee.clone(), Some(slot.clone()));
                }
            } else if let Some(span) = gap_span(&effect) {
                if recorded.insert(span) {
                    self.push_opened(span, None, None, None);
                }
            }
        }
    }
}

// A forwarded transaction is already recorded at the call site, but its `query`
// and `client` members may not be. Other properties, such as `tx.id`, are data.
fn gap_span(effect: &InventoryEffect) -> Option<(u32, u32)> {
    match effect {
        InventoryEffect::Unresolved { origin, call_span }
        | InventoryEffect::MemberRead { origin, call_span } => {
            property(origin).is_none_or(runs_sql).then_some(*call_span)
        }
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
pub(super) fn property(origin: &ExecutorOrigin) -> Option<&str> {
    match origin {
        ExecutorOrigin::ParamProp(_, property)
        | ExecutorOrigin::ParamUnmodeled(_, Some(property)) => Some(property),
        _ => None,
    }
}

fn runs_sql(property: &str) -> bool {
    matches!(property, "query" | "client")
}

impl<'a> BodyWalker<'a, '_> {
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
                gap: None,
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
        let Expression::Identifier(object) = &member.object else {
            return None;
        };
        let Some(ScopeBinding::Options(built)) = self.lookup_binding(object.name.as_str()) else {
            return None;
        };
        built
            .fields
            .iter()
            .find(|(key, _)| key == member.property.name.as_str())
            .and_then(|(_, held)| held.executor().cloned())
    }
    /// SQL that `callee` runs itself. No rule reads SQL run through a field of a
    /// local object, `options.query(sql)`, so that is a gap.
    pub(super) fn record_direct(
        &mut self,
        callee: &Expression<'a>,
        held: TrackedBinding,
        span: Span,
    ) {
        let mut root = unwrap_ts_wrappers(callee);
        while let Expression::StaticMemberExpression(member) = root {
            root = unwrap_ts_wrappers(&member.object);
        }
        if self.known_fields(root).is_some() {
            self.mark_unresolved(held, span);
        } else {
            self.helper.effects.push(InventoryEffect::DirectSql {
                origin: held.origin,
                call_span: (span.start, span.end),
            });
        }
    }
}
