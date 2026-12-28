//! Keep a write symbolic until its caller supplies the actual parameters.
use super::{is_plain_literal, unwrap_ts_wrappers, Expression};
use crate::embedded::tags::SqlTagNames;

#[derive(Clone)]
pub(in crate::embedded) enum Source {
    Plain,
    Name(u32, String),
    Unknown,
}

impl Source {
    pub(in crate::embedded) fn of(expr: &Expression<'_>) -> Self {
        match unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => Self::Name(id.span.start, id.name.to_string()),
            Expression::NullLiteral(_) | Expression::BigIntLiteral(_) => Self::Plain,
            Expression::TemplateLiteral(template) if template.expressions.is_empty() => Self::Plain,
            value if is_plain_literal(value) => Self::Plain,
            _ => Self::Unknown,
        }
    }
}

impl SqlTagNames {
    pub(in crate::embedded) fn locally_bound(&self, at: u32) -> bool {
        self.fragments.offsets.contains_key(&at)
    }

    pub(in crate::embedded) fn parameter_writes(&self, at: u32) -> &[(String, Source)] {
        self.fragments
            .parameter_writes
            .get(&self.fragments.declaration(at))
            .map_or(&[], Vec::as_slice)
    }

    pub(in crate::embedded) fn specialize(
        &self,
        source: &Source,
        params: &[Option<u32>],
        args: &[Source],
    ) -> Source {
        let Source::Name(at, name) = source else {
            return source.clone();
        };
        let facts = &self.fragments;
        let binding = facts.binding(name, *at);
        if facts.plain.contains(&binding) {
            return Source::Plain;
        }
        if facts.imported.contains(&binding) {
            return source.clone();
        }
        // A reassigned parameter no longer proves anything about the write.
        let key = (false, binding.clone());
        if facts.keys.contains(&key)
            || facts.opaque.contains(&key)
            || facts.aliases.contains_key(&key)
        {
            return Source::Unknown;
        }
        if let Some(index) = params
            .iter()
            .position(|p| p.is_some_and(|id| facts.declaration(id) == binding))
        {
            if let Some(arg) = args.get(index) {
                return self.specialize(arg, &[], &[]);
            }
        }
        Source::Unknown
    }
}
