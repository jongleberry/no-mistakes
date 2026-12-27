use super::{NamedProjects, Ownership, ProjectFiles};
use std::path::Path;

impl NamedProjects {
    /// Unnamed projects own files too. A planning fallback alone is not proof
    /// that the runner selects a file.
    pub(crate) fn ownership(&self, path: &Path, rel: &str) -> Ownership {
        let mut result = if self.unknown_projects {
            Ownership::Possible
        } else {
            Ownership::Excluded
        };
        for (_, files) in &self.projects {
            match files {
                ProjectFiles::Directory(directory) => {
                    if directory.patterns.may_match(path) {
                        result = Ownership::Possible;
                    }
                }
                ProjectFiles::Filter {
                    filter,
                    confirmed,
                    proof,
                } => {
                    let selected = match proof {
                        Some(globs) => globs.0.is_match(rel) && !globs.1.is_match(rel),
                        None => filter.is_match(rel),
                    };
                    if selected {
                        if *confirmed || filter.matches_after_fallback(rel) {
                            return Ownership::Confirmed;
                        }
                        result = Ownership::Possible;
                    }
                }
            }
        }
        result
    }
}
