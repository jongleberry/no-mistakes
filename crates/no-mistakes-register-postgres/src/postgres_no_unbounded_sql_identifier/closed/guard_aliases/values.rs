//! Values that are bounded when every part of them is.
use super::{
    bounded, guard_applies, guard_subject_holds, written_since, CallableId, GuardKind, Proof,
};
use no_mistakes_core::codebase::dependencies::extract::{TextOrigin, ValueExpression};
use no_mistakes_core::fx::FxHashSet;

impl Proof<'_, '_> {
    pub(super) fn has_guard(
        &self,
        reference: (&str, usize, u32, &[String]),
        context: Option<CallableId>,
    ) -> bool {
        let (name, scope, offset, members) = reference;
        self.flow.finite_identifier_guards.iter().any(|guard| {
            guard.name == name
                && (if matches!(guard.kind, GuardKind::Lookup) {
                    self.bindings
                        .value(&self.call.file, scope, name, offset)
                        .is_some_and(|binding| bounded(self.flow, binding, members, true))
                } else {
                    guard.members.as_slice() == members
                })
                && guard.context == context
                && offset >= guard.from
                && offset < guard.until
                && guard_subject_holds(
                    self.flow,
                    self.bindings.value(&self.call.file, scope, name, offset),
                    name,
                    scope,
                    guard,
                )
                && !written_since(self.flow, guard, offset)
                && guard_applies(
                    self.graph,
                    self.opts,
                    self.facts,
                    self.bindings,
                    &self.call.file,
                    guard,
                )
        })
    }

    pub(super) fn member_expression(
        &self,
        value: &ValueExpression,
        members: &[String],
        origin: Option<&TextOrigin>,
        seen: &mut FxHashSet<(usize, String, u32)>,
    ) -> bool {
        let Some((key, rest)) = members.split_first() else {
            return self.expression(value, origin, seen);
        };
        let inner = Proof {
            allow_closed_types: true,
            ..*self
        };
        match value {
            ValueExpression::Object(fields, _) => fields.get(key).is_some_and(|field| {
                let field_origin = origin.and_then(|origin| origin.fields.get(key));
                inner.member_expression(field, rest, field_origin, seen)
            }),
            ValueExpression::OpenObject(fields, spreads, dynamic) => {
                if let Some(field) = fields.get(key) {
                    let field_origin = origin.and_then(|origin| origin.fields.get(key));
                    return inner.member_expression(field, rest, field_origin, seen);
                }
                !spreads.is_empty()
                    && dynamic.is_empty()
                    && spreads
                        .iter()
                        .all(|spread| inner.member_expression(spread, members, None, seen))
            }
            ValueExpression::Member(base, inner_key) => {
                let mut deeper = Vec::with_capacity(members.len() + 1);
                deeper.push(inner_key.clone());
                deeper.extend_from_slice(members);
                inner.member_expression(base, &deeper, None, seen)
            }
            ValueExpression::Named {
                name,
                scope,
                offset,
                context,
            } => inner.reference((name, scope.unwrap_or(0), *offset, members), *context, seen),
            ValueExpression::Either(left, right)
            | ValueExpression::Nullish(left, right)
            | ValueExpression::Default(left, right) => inner.every_member(
                [left.as_ref(), right.as_ref()].into_iter(),
                members,
                origin,
                seen,
            ),
            ValueExpression::Derived(parts) => {
                !parts.is_empty() && inner.every_member(parts.iter(), members, origin, seen)
            }
            ValueExpression::Awaited(next) => inner.member_expression(next, members, origin, seen),
            _ => false,
        }
    }

    pub(super) fn every<'v>(
        &self,
        parts: impl Iterator<Item = &'v ValueExpression>,
        origin: Option<&TextOrigin>,
        seen: &mut FxHashSet<(usize, String, u32)>,
    ) -> bool {
        self.every_member(parts, &[], origin, seen)
    }

    fn every_member<'v>(
        &self,
        parts: impl Iterator<Item = &'v ValueExpression>,
        members: &[String],
        origin: Option<&TextOrigin>,
        seen: &mut FxHashSet<(usize, String, u32)>,
    ) -> bool {
        parts.enumerate().all(|(index, part)| {
            let origin = origin
                .and_then(|origin| origin.parts.get(index))
                .and_then(Option::as_ref);
            self.member_expression(part, members, origin, seen)
        })
    }

    /// A local that statements write again is bounded when its initializer and
    /// every write to it are, each at its own position. `None` for a local that
    /// keeps one value, and for one with a write that records no value.
    pub(super) fn written_local(
        &self,
        name: &str,
        scope: usize,
        offset: u32,
        seen: &mut FxHashSet<(usize, String, u32)>,
    ) -> Option<bool> {
        // A sibling block can declare the same name again. Its own binding wins.
        let binding = self.bindings.value(&self.call.file, scope, name, offset);
        let rewritten = self.bindings.rewritten(&self.call.file, scope, name);
        let local = rewritten.filter(|local| {
            local.declared_at <= offset
                && binding.is_none_or(|binding| binding.declared_at == local.declared_at)
        })?;
        let key = (scope, name.to_string(), local.declared_at);
        // A value built from itself adds no source of its own.
        if !seen.insert(key.clone()) {
            return Some(true);
        }
        let proven = local
            .values
            .iter()
            .all(|(value, origin)| self.expression(value, *origin, seen));
        seen.remove(&key);
        Some(proven)
    }
}
