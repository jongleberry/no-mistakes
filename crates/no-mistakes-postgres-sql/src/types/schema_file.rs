use super::{
    SqlAddColumnMetadata, SqlCreateIndexMetadata, SqlDropIndexMetadata, SqlForeignKeyMetadata,
    SqlMigrationDefinitionEvent, SqlNamedConstraint, SqlSettingUse, SqlStatementKind,
    SqlTableSchemaEvent, SqlUnnamedConstraint,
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
    /// Index named by a complete, narrowly recognized unsupported ALTER INDEX statement.
    pub unsupported_index: Option<(Option<String>, String)>,
    /// Uncertainty inside an identified procedural body, including malformed body SQL.
    pub procedural_body: bool,
    /// The same `DO` block runs an `EXECUTE` whose text nobody can read.
    pub beside_unread: bool,
    /// Lexical statement ordinals, including enclosing routine bodies.
    pub source_order: Vec<usize>,
    /// INSERT relevance belongs to this failed chunk, never a valid sibling.
    pub insert_keyword_count: usize,
    /// Successfully recovered INSERTs from this same failed chunk.
    pub recovered_insert_count: usize,
    pub has_top_level_not_exists: bool,
    /// Partial AST recovery can prove schema facts while leaving DML uncertainty.
    pub schema_unanalyzable: bool,
    /// A recognized routine drop undone by a proven transaction rollback.
    #[doc(hidden)]
    pub rolled_back_for_replay: bool,
    /// A failed routine wrapper leaves statement diagnostics to its exact lexical leaf.
    pub statement_unanalyzable: bool,
    #[doc(hidden)]
    pub cascade_drop: bool,
    #[doc(hidden)]
    pub drop_routine: bool,
    /// Required database identity and complete target schema set for a recovered non-cascading DROP ROUTINE.
    #[doc(hidden)]
    pub restricted_routine_schemas: Option<(Option<String>, BTreeSet<String>)>,
    #[doc(hidden)]
    pub preserves_table_presence: bool,
    #[doc(hidden)]
    pub unknown_explain_may_write: Option<bool>,
    #[doc(hidden)]
    pub column_scope: SqlUnreadColumnScope,
}

/// The tables whose columns a statement without an AST can change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum SqlUnreadColumnScope {
    #[default]
    AnyTable,
    /// Schema and name of a table; its descendants inherit the change.
    Table(Option<String>, String),
    /// Can change a column's type or presence, but not which columns are generated.
    NoTable,
    /// Changes nothing that the schema replay records, about columns or otherwise.
    Nothing,
}

impl SqlUnanalyzableStatement {
    pub(crate) fn drops_routine_inventory(&self) -> bool {
        let mut words = self.head.split_whitespace();
        self.drop_routine
            || (self.valid_unsupported
                && matches!((words.next(), words.next()), (Some(first), Some(second))
                    if first.eq_ignore_ascii_case("DROP") && second.eq_ignore_ascii_case("OWNED")))
    }
}

/// Schema facts for one SQL file read through `SourceStore`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SqlSchemaFileFacts {
    #[doc(hidden)]
    pub varchar_operators: Vec<(Vec<usize>, String, String)>,
    #[doc(hidden)]
    pub integer_operators: Vec<(Vec<usize>, String, String)>,
    #[doc(hidden)]
    pub mixed_operators: Vec<(Vec<usize>, String, String)>,
    #[doc(hidden)]
    pub operator_history_unknown: bool,
    #[doc(hidden)]
    pub comparison_overloads: Vec<crate::schema_state::OverloadDeclaration>,
    #[doc(hidden)]
    pub temporary_type_shadow: bool,
    pub path: PathBuf,
    /// Lines that a migration tool runs only to undo the migration.
    pub rollback_lines: Vec<std::ops::Range<usize>>,
    /// Schema projection that keeps executable DO blocks and leaves stored routines opaque.
    pub ddl_projection: Option<Box<SqlSchemaFileFacts>>,
    /// Full-script gaps when migration replay omits rollback sections.
    pub script_gaps: Option<Vec<SqlUnanalyzableStatement>>,
    pub unanalyzable_statements: Vec<SqlUnanalyzableStatement>,
    pub tables: Vec<SqlCreateTableMetadata>,
    /// Qualified CREATE/ALTER/DROP operations in statement order for live-column catalogs.
    pub table_events: Vec<SqlTableSchemaEvent>,
    /// Table events rolled back within the migration alongside their rollback position.
    #[doc(hidden)]
    pub rolled_back_table_events: Vec<(SqlTableSchemaEvent, (usize, usize))>,
    /// Top-level CREATE TABLE and ALTER TABLE INHERIT events undone by rollback.
    pub rolled_back_declarations: Vec<crate::schema_state::SqlSchemaEvent>,
    /// Renames visible only until their transaction or savepoint rolls back.
    pub rolled_back_renames: Vec<(crate::schema_state::SqlSchemaEvent, (usize, usize))>,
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
    pub unanalyzable_sql_lines: Vec<(usize, String)>,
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
        let mut preceding = self.search_path_changes.range(..pos);
        preceding.next_back().map(|(_, path)| path)
    }

    pub fn script_gaps(&self) -> &[SqlUnanalyzableStatement] {
        self.script_gaps
            .as_deref()
            .unwrap_or(&self.unanalyzable_statements)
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

    pub fn set_rollback_lines(&mut self, lines: Vec<std::ops::Range<usize>>) {
        if let Some(ddl) = &mut self.ddl_projection {
            ddl.rollback_lines.clone_from(&lines);
        }
        self.rollback_lines = lines;
    }
}
