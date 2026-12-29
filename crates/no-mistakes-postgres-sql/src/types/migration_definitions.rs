use std::collections::BTreeSet;

#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SqlMigrationDefinition {
    pub name: Vec<String>,
    pub argument_types: Option<Vec<String>>,
}

#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlMigrationDefinitionEvent {
    Create {
        definition: SqlMigrationDefinition,
        unqualified_index_table: Option<String>,
        index_owner: Option<SqlMigrationIndexOwner>,
        line: usize,
    },
    ConstraintIndex {
        table: [String; 2],
        qualified: bool,
        source_order: usize,
    },
    Drop(SqlMigrationDefinition),
    DropIndex(Vec<String>),
    DropTable {
        table: [String; 2],
        qualified: bool,
    },
    DropFunction(Vec<String>),
    ResetDefinitions,
    ResetFunctions,
    ResetIndexes,
    TableCreated {
        table: [String; 2],
        qualified: bool,
    },
    TableInheritance {
        table: [String; 2],
        parent: [String; 2],
        add: bool,
        partition: bool,
        qualified: bool,
    },
    AlterIndexOwner {
        table: [String; 2],
        effect: SqlMigrationIndexEffect,
        qualified: bool,
    },
    SearchPath {
        default: bool,
        assignment: bool,
        local: bool,
    },
    TemporaryTable {
        name: String,
        on_commit_drop: bool,
    },
    TransactionStart,
    TransactionEnd {
        chain: bool,
        rolled_back: bool,
    },
    Savepoint(String),
    RollbackToSavepoint(String),
    ReleaseSavepoint(String),
    /// `DISCARD TEMP` or `DISCARD ALL`: the session has no temporary relations.
    DiscardTemporary {
        all: bool,
    },
    /// Code the analysis cannot see ran: `CALL`, `EXECUTE`, an executable `DO`
    /// block, or a query calling a function outside the built-in inventory. It may
    /// change any definition, `search_path`, or the session's temporary relations.
    /// `can_end_transaction` is true for procedures and `DO` blocks that can
    /// commit or roll back an enclosing transaction.
    OpaqueExecution {
        line: usize,
        can_end_transaction: bool,
    },
    Reset,
}

#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlMigrationIndexOwner {
    pub source_order: usize,
    pub table: [String; 2],
    pub columns: BTreeSet<String>,
}

#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlMigrationIndexEffect {
    DropColumns { names: Vec<String>, only: bool },
    RenameColumn { from: String, to: String },
    RenameTable([String; 2]),
    InvalidateName(String),
}
