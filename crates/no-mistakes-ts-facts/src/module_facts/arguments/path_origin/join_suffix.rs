use super::{PathAnchor, PathOrigin};

impl PathOrigin {
    /// Append `tail` as trailing components of `self`.
    pub(super) fn append(self, tail: Self) -> Self {
        self.append_using(tail, Self::append_single)
    }

    pub(super) fn join_append(self, tail: Self) -> Self {
        self.append_using(tail, Self::append_joined)
    }

    fn append_joined(self, tail: Self) -> Self {
        let suffix = if tail.dynamic {
            tail.known_join_suffix
        } else if tail.inexact_components
            || tail.ambiguous_segments
            || !matches!(tail.anchor, PathAnchor::Relative | PathAnchor::Absolute)
        {
            0
        } else {
            // Literal parent steps can consume previously proven components.
            let parents = tail
                .segments
                .iter()
                .take_while(|part| *part == "..")
                .count();
            self.known_join_suffix.saturating_sub(parents) + tail.segments.len() - parents
        };
        let mut joined = self.append_single(tail);
        if joined.dynamic {
            joined.known_join_suffix = suffix;
            // A glob can walk the unknown prefix before it reaches the known suffix.
            joined.unsafe_glob_segments |= suffix != 0;
            joined.unsafe_node_glob_segments |= suffix != 0;
        }
        joined
    }

    fn append_using(self, tail: Self, append: fn(Self, Self) -> Self) -> Self {
        if self.alternatives.is_empty() && tail.alternatives.is_empty() {
            return append(self, tail);
        }
        Self::alternatives(
            self.atoms()
                .iter()
                .flat_map(|base| {
                    tail.atoms().iter().map(move |tail| {
                        if tail.anchor == PathAnchor::Unknown {
                            tail.clone()
                        } else {
                            append(base.clone(), tail.clone())
                        }
                    })
                })
                .collect(),
        )
    }
}
