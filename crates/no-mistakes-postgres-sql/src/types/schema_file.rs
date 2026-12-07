use super::{
    SqlAddColumnMetadata, SqlCreateIndexMetadata, SqlDropIndexMetadata, SqlForeignKeyMetadata,
    SqlNamedConstraint, SqlSettingUse, SqlStatementKind, SqlTableSchemaEvent, SqlUnnamedConstraint,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// One `CREATE TABLE` after PostgreSQL dialect parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlCreateTableMetadata {
    pub table_name: String,
    pub columns: Vec<SqlColumnMetadata>,
}

/// Column facts later generated-column and lock-ordering rules can query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlColumnMetadata {
    pub name: String,
    pub type_name: Option<String>,
    pub constraints: Vec<String>,
    pub is_primary_key: bool,
    pub is_generated: bool,
    pub generated_expression: Option<String>,
    pub generated_function: Option<String>,
    pub generated_function_arg_columns: Vec<String>,
    pub generated_source_columns: Vec<String>,
}

/// A name introduced by one migration statement, unquoted and schema-unqualified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlDeclaredIdentifier {
    pub name: String,
    pub line: usize,
}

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
    OpaqueExecution,
    Reset,
}

/// One SQL chunk that lenient parsing recovered partially or could not recover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlUnanalyzableStatement {
    pub line: usize,
    pub error_line: Option<usize>,
    pub column: usize,
    pub head: String,
    #[doc(hidden)]
    pub ratchet_text: String,
    /// A complete, narrowly recognized PostgreSQL grammar unsupported by the AST parser.
    pub valid_unsupported: bool,
    /// Uncertainty inside an identified procedural body, including malformed body SQL.
    pub procedural_body: bool,
    /// Lexical statement ordinals, including enclosing routine bodies.
    pub source_order: Vec<usize>,
    /// INSERT relevance belongs to this failed chunk, never a valid sibling.
    pub insert_keyword_count: usize,
    /// Successfully recovered INSERTs from this same failed chunk.
    pub recovered_insert_count: usize,
    pub has_top_level_not_exists: bool,
    /// Partial AST recovery can prove schema facts while leaving DML uncertainty.
    pub schema_unanalyzable: bool,
    /// A failed routine wrapper leaves statement diagnostics to its exact lexical leaf.
    pub statement_unanalyzable: bool,
    #[doc(hidden)]
    pub cascade_drop: bool,
}

/// Schema facts for one SQL file read through `SourceStore`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SqlSchemaFileFacts {
    pub path: PathBuf,
    /// Schema projection that keeps executable DO blocks and leaves stored routines opaque.
    pub ddl_projection: Option<Box<SqlSchemaFileFacts>>,
    pub unanalyzable_statements: Vec<SqlUnanalyzableStatement>,
    pub tables: Vec<SqlCreateTableMetadata>,
    /// Qualified CREATE/ALTER/DROP operations in statement order for live-column catalogs.
    pub table_events: Vec<SqlTableSchemaEvent>,
    /// Ordered schema-state replay events extracted during the shared schema-facts pass.
    pub schema_events: Vec<crate::schema_state::SqlSchemaEvent>,
    /// Effective top-level search path changes keyed by statement position.
    pub search_path_changes: BTreeMap<(usize, usize), super::SqlCreationNamespace>,
    /// Distinguishes an empty execution projection from legacy hand-built facts.
    pub table_events_collected: bool,
    pub indexes: Vec<SqlCreateIndexMetadata>,
    pub dropped_indexes: Vec<SqlDropIndexMetadata>,
    pub dropped_tables: Vec<SqlDropIndexMetadata>,
    pub foreign_keys: Vec<SqlForeignKeyMetadata>,
    pub add_columns: Vec<SqlAddColumnMetadata>,
    pub unnamed_constraints: Vec<SqlUnnamedConstraint>,
    /// Lines of explicit default transactions that contain one complete DML statement.
    pub single_statement_transactions: Vec<usize>,
    pub query_marker_tokens_unavailable: bool,
    pub complex_queries: Vec<super::SqlComplexQuery>,
    pub unanalyzable_sql_lines: Vec<usize>,
    pub catalog_usage: Option<crate::usage::SqlCatalogUsage>,
    pub statement_kinds: Vec<SqlStatementKind>,
    pub setting_uses: Vec<SqlSettingUse>,
    #[doc(hidden)]
    pub clause_uses: Vec<super::SqlPolicyClauseUse>,
    #[doc(hidden)]
    pub trigger_row_lock_lines: Vec<usize>,
    pub function_calls: Vec<super::super::SqlFunctionCallFact>,
    pub not_valid_constraints: Vec<SqlNamedConstraint>,
    pub validated_constraints: Vec<SqlNamedConstraint>,
    pub declared_identifiers: Vec<SqlDeclaredIdentifier>,
    #[doc(hidden)]
    pub definition_events: Vec<SqlMigrationDefinitionEvent>,
}

impl SqlSchemaFileFacts {
    pub fn search_path_before(&self, pos: (usize, usize)) -> Option<&super::SqlCreationNamespace> {
        self.search_path_changes
            .range(..pos)
            .next_back()
            .map(|(_, p)| p)
    }

    pub fn ddl_facts(&self) -> &Self {
        self.ddl_projection.as_deref().unwrap_or(self)
    }

    pub fn set_path(&mut self, path: PathBuf) {
        if let Some(ddl) = &mut self.ddl_projection {
            ddl.set_path(path.clone());
        }
        self.path = path;
    }
}

#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlMigrationIndexOwner {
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
