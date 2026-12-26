//! What an options object still holds of the executor it was made from.

use super::body::{BodyWalker, TrackedBinding};
use super::body_alias::resolve_tracked_expr;
use super::body_proof::Held;
use super::body_spread::{static_name, Later};
use super::model::{ExecutorOrigin, ExecutorSlot, HelperCallee, InventoryEffect};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, ObjectPropertyKind};
use oxc_ast_visit::Visit;

/// Forward each executor that `value`, an options object with known properties,
/// passes to `call`: as an argument, or spread before the properties in `rest`,
/// one of which may replace it.
pub(super) fn forward_known<'a>(
    walker: &mut BodyWalker<'a, '_>,
    value: &Expression<'a>,
    rest: Option<&[ObjectPropertyKind<'a>]>,
    (arg_index, positioned): (usize, bool),
    call: &CallExpression<'a>,
    callee: &Option<HelperCallee>,
) -> bool {
    let Some(built) = super::library_built::built(walker, value).cloned() else {
        return false;
    };
    for (key, held) in built.fields {
        let (binding, slot) = match held {
            Held::Executor(binding) => (
                binding,
                ExecutorSlot::OptionProperty(arg_index, key.clone()),
            ),
            Held::Holder(binding) => (binding, ExecutorSlot::OptionHolder(arg_index, key.clone())),
            Held::Another | Held::Unread => continue,
        };
        let (binding, later) = match rest {
            Some(rest) => (binding.passed_by(value), walker.later(rest, &key)),
            None => (binding, Later::Keeps),
        };
        let later = if later == Later::Unread
            && rest.is_some_and(|r| {
                super::body_options_spread::later_same_executor(walker, r, &key, &binding.origin)
            }) {
            Later::Replaces
        } else {
            later
        };
        match later {
            Later::Replaces => {}
            Later::Unread => walker.mark_unresolved(binding, call.span),
            Later::Keeps if !positioned => walker.mark_unresolved(binding, call.span),
            Later::Keeps => walker.helper.effects.push(InventoryEffect::ForwardCall {
                origin: binding.origin,
                call_span: (call.span.start, call.span.end),
                gap: binding.gap,
                callee: callee.clone(),
                target_slot: slot,
                passthrough_options: false,
            }),
        }
    }
    for (binding, excluded) in built.spreads {
        let origin = super::body_options_build::with_excluded(binding.origin, &excluded);
        let spread_binding = TrackedBinding {
            origin: origin.clone(),
            ..binding
        };
        if !positioned {
            walker.mark_unresolved(spread_binding, call.span);
            continue;
        }
        let next_origin = match rest {
            Some(rest)
                if super::opened::property(&origin).is_some()
                    && walker.later(rest, "query") != Later::Keeps =>
            {
                if walker.later(rest, "query") == Later::Unread
                    && super::body_options_spread::later_same_executor(
                        walker, rest, "query", &origin,
                    )
                {
                    continue;
                }
                walker.mark_unresolved(spread_binding, call.span);
                continue;
            }
            Some(rest) => walker.without_replaced(origin, rest, true),
            None => origin,
        };
        walker.helper.effects.push(InventoryEffect::ForwardCall {
            origin: next_origin,
            call_span: (call.span.start, call.span.end),
            gap: binding.gap,
            callee: callee.clone(),
            target_slot: ExecutorSlot::Positional(arg_index),
            passthrough_options: true,
        });
    }
    true
}

impl<'a> BodyWalker<'a, '_> {
    /// `origin` without the properties that `properties` replace after a spread, in
    /// an object that is `settled`: nothing sets one of them again.
    pub(super) fn without_replaced(
        &self,
        origin: ExecutorOrigin,
        properties: &[ObjectPropertyKind<'a>],
        settled: bool,
    ) -> ExecutorOrigin {
        let (index, mut keys) = match origin {
            ExecutorOrigin::Param(index) => (index, Vec::new()),
            ExecutorOrigin::Rest(index, keys) => (index, keys),
            other => return other,
        };
        keys.extend(
            properties
                .iter()
                .filter(|_| settled)
                .filter_map(|property| match property {
                    ObjectPropertyKind::ObjectProperty(p) => static_name(&p.key)
                        .filter(|_| self.replaces(&self.held(&p.value)) == Later::Replaces),
                    _ => None,
                }),
        );
        if keys.is_empty() {
            ExecutorOrigin::Param(index)
        } else {
            ExecutorOrigin::Rest(index, keys)
        }
    }

    /// The executor in `{ query: tx }`, an object that runs SQL through `.query`
    /// just as the executor itself does.
    pub(super) fn query_holder(&self, value: &Expression<'a>) -> Option<TrackedBinding> {
        let inline;
        let mut passed_by = value;
        let fields = match unwrap_ts_wrappers(value) {
            Expression::ObjectExpression(object) => {
                let (fields, spreads, _) = self.object_fields(object, true)?;
                if !spreads.is_empty() {
                    return None;
                }
                inline = fields;
                for property in &object.properties {
                    if let ObjectPropertyKind::ObjectProperty(p) = property {
                        if static_name(&p.key).is_some_and(|key| key == "query") {
                            passed_by = &p.value;
                        }
                    }
                }
                &inline
            }
            value => self.known_fields(value)?,
        };
        let mut held = fields
            .iter()
            .filter_map(|(key, held)| Some((key, held.any_executor()?, held)));
        match (held.next(), held.next()) {
            (Some((key, binding, Held::Executor(_))), None) if key == "query" => {
                Some(binding.clone().passed_by(passed_by))
            }
            _ => None,
        }
    }

    /// Visit what an inline options object holds beside its executor.
    pub(super) fn visit_other_fields(&mut self, value: &Expression<'a>) {
        let Expression::ObjectExpression(object) = unwrap_ts_wrappers(value) else {
            return;
        };
        for property in &object.properties {
            if let ObjectPropertyKind::ObjectProperty(p) = property {
                if resolve_tracked_expr(self, &p.value).is_none() {
                    self.visit_expression(&p.value);
                }
            }
        }
    }
}
