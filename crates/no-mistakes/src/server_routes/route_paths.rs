use super::normalize::{join_paths, join_paths_for_matching};

#[derive(Clone, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(super) struct RoutePaths {
    pub reported: String,
    pub matching: Option<String>,
}

impl RoutePaths {
    pub fn append(&self, suffix: &str) -> Self {
        Self::join(&self.reported, suffix, self.matching_path(), suffix)
    }

    pub fn prepend(&self, prefix: &str) -> Self {
        Self::join(prefix, &self.reported, prefix, self.matching_path())
    }

    fn matching_path(&self) -> &str {
        self.matching.as_deref().unwrap_or(&self.reported)
    }

    fn join(prefix: &str, suffix: &str, matching_prefix: &str, matching_suffix: &str) -> Self {
        let reported = join_paths(prefix, suffix);
        let matching = if matching_prefix.contains('?') || matching_suffix.contains('?') {
            let joined = join_paths_for_matching(matching_prefix, matching_suffix);
            (joined != reported).then_some(joined)
        } else {
            None
        };
        Self { reported, matching }
    }
}
