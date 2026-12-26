//! Gaps at the uses of a transaction in the function that opens it.
//!
//! The same body walk that summarizes a helper receiving a transaction runs over
//! the whole file with each opened transaction tracked like a parameter, so an
//! unrecognized use is a gap in both places.

use super::super::ScopeVisitor;
use super::body::{BodyWalker, ScopeBinding, TrackedBinding};
use super::opened_callbacks::OpenedWalk;
use super::opened_calls::option_call;
use super::{ExecutorOrigin, InventoryEffect};
use crate::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, StaticMemberExpression};
use oxc_span::Span;

/// Transaction controls, which run no statement of the caller's.
const CONTROLS: [&str; 3] = ["commit", "rollback", "release"];

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn finish_opened_transaction_gaps(
        &mut self,
        walk: Option<OpenedWalk>,
    ) {
        let Some(OpenedWalk {
            effects,
            left_slots,
            opened_sql,
        }) = walk
        else {
            return;
        };
        self.leave_slots(&left_slots);
        let listed: FxHashSet<(u32, u32)> = self
            .call_spans
            .iter()
            .chain(self.pending_spans.values())
            .copied()
            .collect();
        // Spans that already have a call or a non-library helper invocation to report from.
        let mut recorded = listed.clone();
        recorded.extend(
            self.inventory_helper_invocations
                .iter()
                .filter(|inv| {
                    !inv.callee
                        .as_ref()
                        .is_some_and(|c| c.library(&self.inventory_helpers.library))
                })
                .map(|i| i.span),
        );
        let mut followed = FxHashSet::default();
        for effect in effects {
            let sql = super::opened_sql::followed(&effect, &opened_sql);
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
        self.inventory_helpers.opened_destructured_sql.clear();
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
