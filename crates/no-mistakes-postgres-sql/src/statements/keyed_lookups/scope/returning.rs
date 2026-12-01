use super::{Binding, ScopeStack};

impl ScopeStack {
    pub(in crate::statements::keyed_lookups) fn add_returning_aliases(
        &mut self,
        old: Option<usize>,
        new: Option<usize>,
    ) -> [Option<usize>; 2] {
        [("old", old), ("new", new)].map(|(qualifier, id)| {
            if self
                .frames
                .iter()
                .flatten()
                .any(|b| b.qualifier == qualifier)
            {
                return None;
            }
            if let Some(id) = id {
                let frame = self.frames.last_mut().expect("RETURNING requires a scope");
                frame.push(Binding {
                    id,
                    qualifier: qualifier.to_owned(),
                    columns: None,
                });
                Some(id)
            } else {
                Some(self.add_named_alias(qualifier.to_owned()))
            }
        })
    }
}
