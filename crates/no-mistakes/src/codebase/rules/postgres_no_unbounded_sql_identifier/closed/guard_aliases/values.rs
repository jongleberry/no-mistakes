//! Values that are bounded when every part of them is.
use super::Proof;
use crate::codebase::dependencies::extract::{TextOrigin, ValueExpression};
use crate::fx::FxHashSet;
use no_mistakes_postgres_rules::no_unbounded_sql_identifier::rewritten::rewritten;

impl Proof<'_, '_> {
    pub(super) fn every<'v>(
        &self,
        parts: impl Iterator<Item = &'v ValueExpression>,
        origin: Option<&TextOrigin>,
        seen: &mut FxHashSet<(usize, String, u32)>,
    ) -> bool {
        parts.enumerate().all(|(index, part)| {
            let origin = origin
                .and_then(|origin| origin.parts.get(index))
                .and_then(Option::as_ref);
            self.expression(part, origin, seen)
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
        let local = rewritten(self.flow, scope, name).filter(|local| {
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
