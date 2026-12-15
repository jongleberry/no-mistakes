use super::PathOrigin;

impl PathOrigin {
    /// Only a proven suffix survives an opaque prefix or lossy projection.
    pub fn fixed_components(&self, glob: bool) -> impl Iterator<Item = &String> {
        let start = if glob && self.unsafe_node_glob_segments {
            self.segments.len()
        } else if self.dynamic || self.inexact_components || self.ambiguous_segments {
            self.segments.len().saturating_sub(self.known_join_suffix)
        } else {
            0
        };
        let cwd = self.glob_cwd_len.unwrap_or_default();
        let match_base = glob && self.glob_match_base && self.segments.len() == cwd + 1;
        self.segments
            .iter()
            .enumerate()
            .skip(start)
            .take_while(move |(index, part)| {
                (!match_base || *index < cwd)
                    && (!glob || *index < cwd || !part.contains(['*', '?']))
            })
            .map(|(_, part)| part)
    }
}
