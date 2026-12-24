//! Statements outside the replay's model that take no index and no constraint away.
use super::OpaqueSchemaStatement;

pub(in crate::schema_state) const UNMODELED_TABLE_CONSTRAINT: &str =
    "unsupported table constraint is not statically modeled";
pub(in crate::schema_state) const UNMODELED_ADD_CONSTRAINT: &str = "unmodeled ADD CONSTRAINT";
pub(in crate::schema_state) const UNKNOWN_INDEX_RENAME: &str =
    "ALTER INDEX RENAME target cannot be resolved statically";
pub(in crate::schema_state) const UNKNOWN_INDEX_PARENT: &str =
    "ALTER INDEX ATTACH PARTITION parent cannot be resolved statically";

impl OpaqueSchemaStatement {
    /// Whether every earlier index and constraint is still there after it. An `EXCLUDE`
    /// constraint only adds one, with an index of its own.
    pub fn removes_nothing(&self) -> bool {
        [UNMODELED_TABLE_CONSTRAINT, UNMODELED_ADD_CONSTRAINT].contains(&self.reason.as_str())
    }

    /// A rename or an attach whose index the replay does not know.
    pub fn moves_unknown_index(&self) -> bool {
        [UNKNOWN_INDEX_RENAME, UNKNOWN_INDEX_PARENT].contains(&self.reason.as_str())
    }
}
