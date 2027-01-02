use std::{collections::BTreeSet, sync::Arc};
/// One `SELECT` that names relations in FROM/JOIN.
#[derive(Clone, PartialEq, Eq)]
pub struct SqlSelectFact {
    #[doc(hidden)]
    pub sql_position: (usize, usize),
    pub line: usize,
    /// Physical relations, excluding visible CTE aliases (all siblings for recursive WITH).
    pub tables: Vec<String>,
    pub predicate_sql: String,
    pub exists_set_operations: Vec<SqlExistsSetOpFact>,
    /// Base-table instances in this SELECT, with columns proven constrained.
    pub relations: Vec<SqlRelationPredicateFact>,
    /// True when this SELECT is the query of `INSERT … SELECT` (including nested
    /// selects inside that query).
    pub in_insert_select: bool,
    /// Lines of `NOT IN (SELECT …)` and `NOT (… IN (SELECT …))`.
    pub not_in_subqueries: Vec<usize>,
    /// Original SQL columns corresponding to `not_in_subqueries`.
    pub not_in_columns: Vec<usize>,
    /// `COUNT(*)` compared with 0 or 1 to test existence, with `negated` for zero rows.
    pub count_existence_checks: Vec<SqlCountExistenceFact>,
    /// `*` / `alias.*` projections over base FROM relations.
    pub star_projections: Vec<SqlStarProjectionFact>,
    /// Bare column references in WHERE, JOIN ON, and ORDER BY.
    pub column_uses: Vec<SqlColumnUseFact>,
    pub catalog_predicates: Vec<SqlCatalogPredicate>,
}
/// Single-relation WHERE disjunctions that require catalog evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlCatalogPredicate {
    pub table: String,
    pub line: usize,
    pub column: usize,
    pub vacuous_columns: Vec<String>,
    pub equal_parameter_columns: Vec<String>,
    pub parameter_cast_types: Vec<String>,
}
/// Where a bare column reference was used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqlColumnClause {
    Where,
    Join,
    OrderBy,
}
/// A bare column reference resolved to a base relation when possible.
///
/// `table` is empty when the name is unqualified and more than one base
/// relation is in scope. The rule may still assign it from schema facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlColumnUseFact {
    pub table: String,
    pub column: String,
    /// Base relations visible at this expression; None when a CTE or derived relation prevents ownership proof.
    pub candidate_tables: Option<Vec<String>>,
    pub clause: SqlColumnClause,
    pub line: usize,
    pub position_column: usize,
}
/// A base relation whose table alias carries positional column aliases.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlStarColumnAliasedRelation {
    pub relation: String,
    pub column_aliases: Vec<String>,
}
/// One lexical scope level visible when resolving a parenthesized row wildcard.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SqlStarScopeLevel {
    pub relations: Vec<String>,
    pub column_aliased_relations: Vec<SqlStarColumnAliasedRelation>,
    pub explicit_columns: Vec<String>,
    pub has_opaque: bool,
}

impl SqlStarScopeLevel {
    pub fn is_empty(&self) -> bool {
        self.relations.is_empty()
            && self.column_aliased_relations.is_empty()
            && self.explicit_columns.is_empty()
            && !self.has_opaque
    }
}

/// How a star projection's target should be resolved against schema/catalog scope.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SqlStarTargetKind {
    #[default]
    Relation,
    RelationUnlessColumns(Vec<String>),
    ParenthesizedIdent {
        ident: String,
        scope_levels: Vec<SqlStarScopeLevel>,
        matched_local_non_base: bool,
    },
    StaticCast,
    UnrecognizedExpr,
}

/// A star projection resolved to one base relation.
///
/// `within_function` is set when the star is an argument (`row_to_json(o.*)`).
/// Bare `COUNT(*)` is not recorded. The rule applies `allowWholeRowFunctions`
/// to that name; the statement pass does not know the configured list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlStarProjectionFact {
    pub relation: String,
    pub qualified: bool,
    pub within_function: Option<String>,
    pub line: usize,
    pub column: usize,
    #[doc(hidden)]
    pub target_kind: SqlStarTargetKind,
}

#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SqlInnerScopePredicateFact {
    pub constrained_columns: Vec<String>,
    pub unqualified_columns: Vec<String>,
    pub pending_comparisons: Vec<(String, bool, Vec<String>)>,
    pub uncertain_unqualified_columns: Vec<String>,
}

/// One base-table instance and the columns a predicate constrains on it.
///
/// `constrained_columns` are resolved (qualified, or unqualified in a
/// single-item FROM). `unqualified_columns` are bare names from a
/// multi-relation FROM whose owner a configured catalog may still prove.
#[derive(Clone, PartialEq, Eq)]
pub struct SqlRelationPredicateFact {
    #[doc(hidden)]
    pub joined_guard: Option<Box<crate::statements::joined_nulls::JoinedGuard>>,
    pub index_filter: Option<Arc<super::index_filter::IndexFilter>>,
    /// Visible IS NULL columns and whether ownership is proven without a catalog.
    pub null_columns: Vec<(SqlNullColumn, bool)>,
    pub table: String,
    pub alias: Option<String>,
    /// Positional names declared at this relation occurrence.
    pub column_aliases: Vec<String>,
    pub constrained_columns: Vec<String>,
    pub unqualified_columns: Vec<String>,
    #[doc(hidden)]
    pub pending_comparisons: Vec<(String, bool, Vec<String>)>,
    #[doc(hidden)]
    pub join_scoped_columns: Vec<(String, Vec<usize>, Vec<String>)>,
    #[doc(hidden)]
    pub null_join_columns: Option<(Vec<usize>, Vec<String>)>,
    #[doc(hidden)]
    pub join_alias_columns: Option<(Vec<usize>, Vec<String>)>,
    #[doc(hidden)]
    pub inner_scope_predicates: Option<Box<SqlInnerScopePredicateFact>>,
    #[doc(hidden)]
    pub uncertain_unqualified_columns: Vec<String>,
    /// For an `UPDATE` or `DELETE`: WHERE and JOIN ON text, and the names used.
    #[doc(hidden)]
    pub write: Option<(Arc<str>, Arc<BTreeSet<String>>)>,
    pub line: usize,
}

/// An `EXISTS` whose subquery uses a set operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlExistsSetOpFact {
    pub restricted: bool,
    /// Qualified `table.column` whose qualifier is not a local FROM/WITH name.
    pub correlated: bool,
    pub line: usize,
    /// SQL column of the `EXISTS` keyword. Embedded SQL rebases with this column.
    pub column: usize,
}

/// A scalar `COUNT(*)` comparison testing presence or absence of matching rows.
///
/// `negated` is true when the comparison tests zero matching rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlCountExistenceFact {
    pub line: usize,
    /// Original SQL column used to map embedded clauses to their source line.
    pub column: usize,
    /// True when the comparison tests zero matching rows (NOT EXISTS).
    pub negated: bool,
    /// The COUNT belongs to an intact scalar subquery.
    pub scalar_subquery: bool,
}

/// A NULL test binds in the scope where the predicate runs, before any enclosing
/// positional join aliases rename its output.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SqlNullColumn {
    pub name: String,
    pub before_join_alias: bool,
    /// A schema-qualified reference whose FROM item uses only the bare name.
    pub qualified_relation: Option<String>,
    /// A qualified join output can only refer to members of that join.
    pub join_peers: Option<Vec<usize>>,
}
