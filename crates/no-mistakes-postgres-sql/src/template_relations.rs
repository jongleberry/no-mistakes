//! The relations one SQL template names, whether or not anything executes it.
use crate::access::SqlAccess;

mod fragment;
mod holes;
mod partial;
mod visitor;
pub use holes::{render_template, FragmentEdges, RenderedTemplate, TemplateHole};
use partial::Fill;
pub use partial::{sql_partial_relations, UNREAD_PART};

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
    /// One-based column in that line.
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
    /// One-based interpolation slots occupying the entire table identifier.
    pub dynamic_slots: Vec<(usize, SqlAccess)>,
    /// Lines and columns where a stand-in is, or ends, a relation name.
    pub stand_ins: Vec<(u32, u32)>,
    /// A statement that may name relations this cannot see, such as `GRANT`.
    pub unread_statement: bool,
    /// A fragment led by a comma, read as a list of values, that would also
    /// read as more tables of a `FROM` list.
    pub may_list_tables: bool,
}

/// Relations of `sql`, a whole statement or a fragment of one. `None` when it
/// does not parse either way.
pub fn sql_template_relations(sql: &str) -> Option<SqlTemplateRelations> {
    let (statements, added) = fragment::parse(sql)?;
    let mut found = visitor::collect(&statements);
    let lines = (found
        .relations
        .iter_mut()
        .map(|relation| &mut relation.line))
    .chain(found.qualifiers.iter_mut().map(|(_, line, _)| line))
    .chain(found.dynamic_names.iter_mut().map(|(line, _)| line));
    for line in lines {
        *line = line.saturating_sub(added).max(1);
    }
    found.may_list_tables = fragment::may_list_tables(sql);
    Some(found)
}

/// Relations of `sql` only when it is whole statements as written, but for an
/// [`UNREAD_PART`], so every position is a position in `sql`.
pub fn sql_statement_relations(sql: &str) -> Option<SqlTemplateRelations> {
    let parse = |sql: &str| crate::parse::parse_postgres_sql(sql).ok();
    let statements = if sql.contains(UNREAD_PART) {
        let fills = [Fill::Fit, Fill::Name, Fill::Joined];
        (fills.into_iter()).find_map(|how| parse(&partial::fill(sql, how)))?
    } else {
        parse(sql)?
    };
    Some(visitor::collect(&statements))
}
