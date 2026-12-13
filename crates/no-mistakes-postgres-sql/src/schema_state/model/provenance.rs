use serde::{Deserialize, Serialize};

/// Source file and 1-based line where a schema object or poisoning statement originated.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SchemaProvenance {
    pub file: String,
    pub line: usize,
    #[serde(skip)]
    pub(crate) replay_step: Option<usize>,
    #[serde(skip)]
    pub(crate) preserves_namespace: bool,
}

impl SchemaProvenance {
    /// Identifies one replay event even when several statements share a line.
    pub fn replay_step(&self) -> Option<usize> {
        self.replay_step
    }

    pub fn new(file: impl Into<String>, line: usize) -> Self {
        Self {
            file: file.into(),
            line: line.max(1),
            replay_step: None,
            preserves_namespace: false,
        }
    }
}
