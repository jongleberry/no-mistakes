//! The relations one SQL template names, whether or not anything executes it.
use crate::access::SqlAccess;

mod fragment;
mod holes;
mod visitor;
pub use holes::{render_template, FragmentEdges, RenderedTemplate, TemplateHole};

/// The stand-in relation a fragment is completed with so that it parses.
const OUTER: &str = "__nm_outer";

/// One place a template names a relation.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SqlTemplateRelation {
    /// The schema as the SQL spells it, folded like PostgreSQL folds names.
    pub schema: Option<String>,
    pub name: String,
    /// One-based line in the rendered SQL.
    pub line: u32,
    /// One-based column in that line. On line 1 of a completed fragment it
    /// also counts the text added before it, so there only `line` is a
    /// position in the rendered SQL.
    pub column: u32,
    pub access: SqlAccess,
}

/// What one template that parses says about relations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SqlTemplateRelations {
    pub relations: Vec<SqlTemplateRelation>,
    /// Column qualifiers that no relation or alias in the text binds.
    /// Each with its line and column.
    pub qualifiers: Vec<(String, u32, u32)>,
    /// Lines and columns where a relation name is partly an unread value.
    pub dynamic_names: Vec<(u32, u32)>,
    /// A statement that may name relations this cannot see, such as `GRANT`.
    pub unread_statement: bool,
    /// A fragment led by a comma, read as a list of values, that would also
    /// read as more tables of a `FROM` list.
    pub may_list_tables: bool,
}

/// Relations of `sql`, a whole statement or a fragment of one. `None` when it
/// does not parse either way.
pub fn sql_template_relations(sql: &str) -> Option<SqlTemplateRelations> {
    let statements = fragment::parse(sql)?;
    let mut found = visitor::collect(&statements);
    found.may_list_tables = fragment::may_list_tables(sql);
    Some(found)
}

/// Relations of `sql` only when it is whole statements as written, so every
/// position is a position in `sql`.
pub fn sql_statement_relations(sql: &str) -> Option<SqlTemplateRelations> {
    let statements = crate::parse::parse_postgres_sql(sql).ok()?;
    Some(visitor::collect(&statements))
}
