use std::{collections::BTreeMap, sync::Arc};

/// Local CREATE supplies a complete parent list. Catalog-only children start
/// with their saved parents, overlaid by the latest action on each edge.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SqlParentLinks {
    pub local: bool,
    pub edges: Vec<SqlParentEdge>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlParentEdge {
    /// Resolve the original name against the edge inventory after a rename.
    pub original_parent: Option<String>,
    pub parent_renames: Vec<usize>,
    pub parent: String,
    pub attached: bool,
    pub sequence: usize,
    pub history_len: usize,
    pub path: Option<Vec<String>>,
    pub presence: Arc<BTreeMap<String, SqlRelationPresence>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingRename {
    pub source: String,
    /// Prior reads share this marker. COMMIT marks only renames that survived
    /// rollback to a savepoint, before the completed facts leave the collector.
    pub committed: Arc<std::sync::OnceLock<()>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColumnAction {
    View,
    GuardedAdd,
    CopiedColumns,
    Like(String),
    Inherited(String),
    RenameSource,
    Drop,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingChange {
    pub implicit_temp_target: bool,
    pub creates_table: bool,
    /// Recovery can omit namespace changes such as ALTER TABLE SET SCHEMA.
    pub incomplete_history: bool,
    /// All columns of a guarded CREATE see the same pre-statement inventory.
    pub guarded_create_start: Option<usize>,
    pub action: ColumnAction,
    pub copy_temporary: Option<Box<SqlPossibleTemporary>>,
    pub table: String,
    pub schema: Option<String>,
    pub path: Option<Vec<String>>,
    pub presence: Arc<BTreeMap<String, SqlRelationPresence>>,
    pub column: Option<String>,
    pub boolean: Option<bool>,
    pub rename: Option<PendingRename>,
    /// Freeze the links when ALTER runs. A later detach cannot undo a
    /// propagated type change, and a later attach cannot propagate it.
    pub recursive: Option<Arc<BTreeMap<String, SqlParentLinks>>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PendingDdl {
    pub views: std::collections::BTreeSet<Vec<String>>,
    pub restored_default: bool,
    pub implicit_path: bool,
    pub changes: Arc<Vec<PendingChange>>,
    pub temporary_resets: Arc<std::collections::BTreeSet<usize>>,
    /// A replayed file already contributes these changes to its catalog.
    pub committed_len: usize,
    /// Statement-time presence supersedes the initial search-path inventory.
    /// A catalog-only rename establishes a name without establishing ancestry.
    pub presence: std::sync::Arc<std::collections::BTreeMap<String, SqlRelationPresence>>,
    /// Only locally established links override final catalog ancestry.
    pub edge_sequence: usize,
    pub parents: Arc<BTreeMap<String, SqlParentLinks>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlRelationPresence {
    Present,
    /// Replay resolved a permanent view at this exact schema-qualified name.
    View,
    /// IF NOT EXISTS proves occupancy but can leave a view in place.
    Occupied,
    Absent,
    Possible,
    /// A bare rename might have filled a qualified vacancy on the default path.
    RenameCandidate,
    /// A guarded rename depends on the input inventory at this source.
    IfPresent(String),
}

impl PendingDdl {
    pub(crate) fn reset_temporary(&mut self) {
        Arc::make_mut(&mut self.temporary_resets).insert(self.changes.len());
    }
}

impl SqlRelationPresence {
    pub(crate) fn created(bare: bool, guarded: bool, previous: Option<&Self>) -> Self {
        // An explicit path can start with a missing or inaccessible schema.
        if bare {
            Self::Possible
        } else if guarded && previous != Some(&Self::Absent) {
            Self::Occupied
        } else {
            Self::Present
        }
    }

    pub(crate) fn occupied(&self) -> bool {
        matches!(self, Self::Present | Self::View | Self::Occupied)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlQueryShape {
    ConstantMaterializedCte,
    CountBooleanExpression,
    CountColumn {
        table: String,
        pending_ddl: PendingDdl,
        column: String,
        possible_temporary: Option<SqlPossibleTemporary>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlQueryShapeFact {
    pub shape: SqlQueryShape,
    pub line: usize,
    pub column: usize,
}
use super::SqlPossibleTemporary;
