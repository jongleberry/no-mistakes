use super::EmbeddedSqlOptions;
use serde::{Deserialize, Serialize};

/// A function of the configured module, and which of its arguments is SQL.
/// Without `statement_argument`, none of them is.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LibraryFunction {
    /// The exported name.
    pub name: String,
    /// Zero-based position of the argument that carries the statement.
    pub statement_argument: Option<usize>,
}

impl EmbeddedSqlOptions {
    /// Declare the parameters of library functions. Order does not matter.
    pub fn with_library_functions(mut self, functions: &[LibraryFunction]) -> Self {
        self.library_functions = functions.to_vec();
        self.library_functions.sort();
        self.library_functions.dedup();
        self
    }
}
