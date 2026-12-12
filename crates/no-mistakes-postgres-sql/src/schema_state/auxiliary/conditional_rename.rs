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
    pub fn conditional_renames(&self) -> &BTreeSet<ConditionalRename> {
        &self.conditional_renames
    }
}
