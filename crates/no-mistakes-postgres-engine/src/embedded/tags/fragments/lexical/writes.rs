//! Keep a write symbolic until its caller supplies the actual parameters.
use super::Binding;
use crate::embedded::tags::SqlTagNames;

#[derive(Clone)]
pub(in crate::embedded) enum Source {
    Plain,
    Name(u32, String),
    Global(u32),
    Call(u32, String),
    Length(u32),
    Choice(Box<[Source; 2]>),
    Sum(Box<[Source; 2]>),
    Spread,
    Unknown,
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

    pub(in crate::embedded) fn field_imports(
        &self,
        object: u32,
        field: &str,
        reaches: impl Fn(u32) -> bool,
    ) -> Vec<String> {
        [Binding::Local(object), Binding::Literal(object)]
            .iter()
            .filter_map(|key| self.fragments.imported_fields.get(key))
            .flatten()
            .filter(|(name, _, at)| name == field && reaches(*at))
            .map(|(_, import, _)| import.clone())
            .collect()
    }

    pub(in crate::embedded) fn specialize(
        &self,
        source: &Source,
        params: &[Option<u32>],
        args: &[Source],
    ) -> Source {
        let facts = &self.fragments;
        if source.plain_with(facts, params, args) {
            return Source::Plain;
        }
        let Source::Name(at, name) = source else {
            return Source::Unknown;
        };
        let binding = facts.binding(name, *at);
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
            if let Some(arg) = args.get(index).or_else(|| {
                facts
                    .defaults
                    .get(&binding)
                    .filter(|_| !matches!(args.last(), Some(Source::Spread)))
            }) {
                return self.specialize(arg, &[], &[]);
            }
        }
        Source::Unknown
    }
}
