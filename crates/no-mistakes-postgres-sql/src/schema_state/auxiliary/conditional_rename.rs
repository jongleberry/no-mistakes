use super::SchemaView;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ConditionalRename {
    pub source: (String, String),
    pub destination: (String, String),
    pub unshadowed_row_names: bool,
}

impl SchemaView {
    /// Effective creation-time path for unresolved unqualified sources.
    pub fn unresolved_source_path(&self) -> Option<&[String]> {
        self.unresolved_source_path.as_deref()
    }

    /// Creation-time candidates through the first definite binding, updated for proven moves.
    pub fn unresolved_source_path_for(&self, name: &str) -> Option<&[String]> {
        if let Some(path) = self.moved_source_paths.get(name) {
            return Some(path);
        }
        let path = self.unresolved_source_path()?;
        let limits = &self.unresolved_source_path_limits;
        let end = limits.get(name).copied().unwrap_or(path.len());
        path.get(..end)
    }

    // A definite move follows the original candidate, even when a possible
    // earlier relation prevented binding. Do not widen any other source's path.
    pub(crate) fn move_candidate(&mut self, source: &(String, String), schema: &str) {
        if !self
            .unresolved_relations
            .iter()
            .any(|name| name.schema.is_none() && name.name == source.1)
        {
            return;
        }
        if let Some(path) = self.unresolved_source_path_for(&source.1) {
            if let Some(index) = path.iter().position(|entry| entry == &source.0) {
                let mut moved = path.to_vec();
                moved[index] = schema.to_owned();
                self.moved_source_paths.insert(source.1.clone(), moved);
            }
        }
    }

    pub fn conditional_renames(&self) -> &BTreeSet<ConditionalRename> {
        &self.conditional_renames
    }
}
