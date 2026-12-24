//! Statements outside the replay's model that take no index and no constraint away.
use super::OpaqueSchemaStatement;

pub(in crate::schema_state) const UNMODELED_TABLE_CONSTRAINT: &str =
    "unsupported table constraint is not statically modeled";
pub(in crate::schema_state) const UNMODELED_ADD_CONSTRAINT: &str = "unmodeled ADD CONSTRAINT";

impl OpaqueSchemaStatement {
    /// Whether every earlier index and constraint is still there after it. An `EXCLUDE`
    /// constraint only adds one, with an index of its own.
    pub fn removes_nothing(&self) -> bool {
        [UNMODELED_TABLE_CONSTRAINT, UNMODELED_ADD_CONSTRAINT].contains(&self.reason.as_str())
    }
}
