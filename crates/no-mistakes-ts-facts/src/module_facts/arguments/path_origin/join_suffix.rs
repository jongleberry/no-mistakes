use super::{PathAnchor, PathOrigin};

impl PathOrigin {
    /// Only a proven suffix survives an opaque prefix or lossy projection.
    pub fn fixed_components(&self) -> &[String] {
        if self.dynamic || self.inexact_components || self.ambiguous_segments {
            &self.segments[self.segments.len().saturating_sub(self.known_join_suffix)..]
        } else {
            &self.segments
        }
    }

    /// A slash in the final literal separates it from the interpolation.
    pub(super) fn template_suffix(&mut self, template: &oxc_ast::ast::TemplateLiteral<'_>) {
        self.mark_inexact();
        let Some(last) = template.quasis.last() else {
            return;
        };
        let text = crate::ast::template_quasi_text(last);
        if !self.dynamic && text.starts_with('/') {
            let suffix = Self::literal(&text);
            if !suffix.raw_parent_steps && !suffix.ambiguous_segments && !suffix.dynamic {
                self.known_join_suffix = suffix.segments.len();
            }
        }
    }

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

impl<'a> super::Projector<'a, '_> {
    pub(super) fn required_path_join(
        &mut self,
        id: &oxc_ast::ast::IdentifierReference<'a>,
        symbol: oxc_semantic::SymbolId,
    ) -> bool {
        self.const_init(id)
            .and_then(|init| self.global_require_source(init))
            .is_some_and(|module| matches!(module.as_str(), "path" | "node:path"))
            && self.path_object_calls_only(symbol)
    }
}
