//! Pattern safety before and after verified runtime normalization.
use super::{PathAnchor, PathOrigin, Projector};
use oxc_ast::ast::Expression;

impl<'a> Projector<'a, '_> {
    pub(super) fn array_glob_pattern(&mut self, expression: &Expression<'a>) -> Option<PathOrigin> {
        let origin = self.path_of(expression);
        // A suffix with a runtime value needs a separate proof about its glob syntax.
        origin
            .atoms()
            .iter()
            .all(|pattern| !pattern.inexact_components && pattern.root_tails.is_empty())
            .then_some(origin)
    }
}

impl PathOrigin {
    pub(super) fn normalized_parent_steps(&mut self) {
        self.raw_parent_steps = false;
        for atom in &mut self.alternatives {
            atom.raw_parent_steps = false;
        }
    }

    /// Safe glob syntax before path normalization can remove components.
    pub fn is_simple_glob(pattern: &str) -> bool {
        Self::is_simple_node_glob(pattern) && !pattern.contains(['(', ')'])
    }

    /// Node treats parentheses without an extglob operator as literal.
    pub fn is_simple_node_glob(pattern: &str) -> bool {
        !pattern.starts_with('!')
            && !pattern.contains(['\\', '{', '}', '[', ']'])
            && !pattern
                .as_bytes()
                .windows(2)
                .any(|pair| pair[1] == b'(' && matches!(pair[0], b'?' | b'*' | b'+' | b'@' | b'!'))
            && !pattern.split('/').any(|part| part == "..")
    }

    pub(super) fn clear_glob_syntax(&mut self) {
        self.unsafe_glob_segments = false;
        self.unsafe_node_glob_segments = false;
        for atom in &mut self.alternatives {
            atom.clear_glob_syntax();
        }
    }

    pub(super) fn normalize_glob_evidence(&mut self) {
        for atom in if self.alternatives.is_empty() {
            std::slice::from_mut(self)
        } else {
            &mut self.alternatives
        } {
            if atom.anchor == PathAnchor::Relative
                && !atom.dynamic
                && !atom.inexact_components
                && !atom.ambiguous_segments
                && (atom.segments.len() <= 1
                    || !no_mistakes_invocation::platform::path::is_windows_host())
            {
                // Only a verified runtime normalization may replace the raw pattern evidence.
                atom.unsafe_node_glob_segments = atom
                    .segments
                    .iter()
                    .any(|segment| segment.contains(':') || !Self::is_simple_node_glob(segment));
                atom.unsafe_glob_segments = atom.unsafe_node_glob_segments
                    || atom
                        .segments
                        .iter()
                        .any(|segment| segment.contains(['(', ')']));
            }
        }
    }
}
