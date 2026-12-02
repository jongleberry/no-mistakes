use super::super::{natural::JoinColumns, Bindings};
use super::UsingSources;
use std::ops::Range;

impl Bindings<'_> {
    pub(in super::super) fn natural_sources(
        &self,
        left: (&JoinColumns, Range<usize>, &UsingSources),
        right: (&JoinColumns, Range<usize>, &UsingSources),
        limits: (bool, bool),
    ) -> UsingSources {
        let (left, left_indices, left_merged) = left;
        let (right, right_indices, right_merged) = right;
        let mut sources = UsingSources::new();
        if limits.1 {
            sources = self.preserved_natural_sources(left_indices, left, right, left_merged);
        }
        if limits.0 {
            for (column, right) in
                self.preserved_natural_sources(right_indices, right, left, right_merged)
            {
                sources.entry(column).or_default().extend(right);
            }
        }
        sources
    }

    fn preserved_natural_sources(
        &self,
        indices: Range<usize>,
        preserved: &JoinColumns,
        peer: &JoinColumns,
        merged: &UsingSources,
    ) -> UsingSources {
        let mut conditional = None;
        peer.peers
            .known_columns
            .iter()
            .map(String::as_str)
            .chain(std::iter::once("id"))
            .filter_map(|column| {
                let sources = if let Some(sources) = merged.get(column) {
                    sources
                } else if preserved
                    .peers
                    .known_columns
                    .iter()
                    .any(|known| known == column)
                {
                    return None;
                } else {
                    let sources = conditional.get_or_insert_with(|| {
                        self.using_operand_sources(indices.clone(), preserved, true)
                    });
                    if sources.is_empty() {
                        return None;
                    }
                    sources
                };
                Some((column.to_owned(), sources.clone()))
            })
            .collect()
    }
}
