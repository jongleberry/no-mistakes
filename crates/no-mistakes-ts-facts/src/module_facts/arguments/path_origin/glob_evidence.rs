//! Pattern safety before and after verified runtime normalization.
use super::{PathAnchor, PathOrigin};

impl PathOrigin {
    pub(super) fn normalized_parent_steps(&mut self) {
        self.raw_parent_steps = false;
        for atom in &mut self.alternatives {
            atom.raw_parent_steps = false;
        }
    }

    /// Safe glob syntax before path normalization can remove components.
    pub fn is_simple_glob(pattern: &str) -> bool {
        !pattern.starts_with('!')
            && !pattern.contains(['\\', '{', '}', '(', ')', '[', ']'])
            && !pattern.split('/').any(|part| part == "..")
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
                atom.unsafe_glob_segments = atom
                    .segments
                    .iter()
                    .any(|segment| segment.contains(':') || !PathOrigin::is_simple_glob(segment));
            }
        }
    }
}
