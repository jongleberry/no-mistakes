use crate::{canonical_order_keys, parse_postgres_sql, CanonicalOrderKey};
use anyhow::{bail, Result};
use collect::collect_statement;
use raw::{raw_conflicts, sanitize};
use single_row::query_is_potentially_multi_row;
use sqlparser::ast::{Insert, SelectItem, SetExpr, TableObject};
use std::collections::{BTreeMap, BTreeSet};

mod collect;
mod prepared;
pub(crate) use prepared::{analyze_parsed, reliable_chunk_tokens, ConflictChunks};
mod pinned;
pub use pinned::{
    expression_is_constant, SqlPinnedJoinEquality, SqlPinnedRelation, SqlPinnedSource,
};
mod raw;
mod scope;
pub use scope::SqlSourceRelation;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod consumer_recovery_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod pinned_join_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod prepared_tests;
mod single_row;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod single_row_tests;
mod unnest;
pub use unnest::{format_unnest_positions, unnest_position_label};
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlConflictInsertFact {
    pub table: String,
    /// Only an explicit pg_temp schema proves session ownership without search_path.
    pub session_private: bool,
    pub target: SqlConflictTarget,
    pub source: SqlInsertSourceShape,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlConflictTarget {
    Columns {
        expressions: Vec<String>,
        predicate: Option<String>,
    },
    Constraint(String),
    Targetless,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SqlInsertSourceShape {
    pub multi_row: bool,
    /// Set when the source reads one or more inner-joined plain relations whose top-level
    /// equalities may bound every relation to one row via catalog unique keys.
    pub pinned_source: Option<SqlPinnedSource>,
    /// Independent join proofs required by a CTE-backed source.
    pub cte_sources: Vec<SqlPinnedSource>,
    /// Select-list expressions by position, for positional `ORDER BY`; `None` with an unexpanded wildcard.
    pub select_list: Option<Vec<String>>,
    /// True when the `SELECT` body contains a wildcard that could not be mapped to known columns.
    pub unexpanded_wildcard: bool,
    pub order: Option<Vec<CanonicalOrderKey>>,
    pub projections: Option<BTreeMap<String, String>>,
    pub order_aliases: BTreeMap<String, String>,
    /// Select-list expressions that are literals or bound parameters.
    pub constant_projections: BTreeSet<String>,
    /// The `FROM` relations, or `None` when they cannot be listed.
    pub relations: Option<Vec<SqlSourceRelation>>,
}

/// Recall-safe prefilter: quoted/commented text may retain extra calls, never
/// discard a real INSERT, including one inside a data-modifying CTE.
#[doc(hidden)]
pub fn may_have_insert(sql: &str) -> bool {
    sql.as_bytes()
        .windows(b"insert".len())
        .any(|word| word.eq_ignore_ascii_case(b"insert"))
}

/// A conflict-only request can omit ordinary INSERTs, including malformed ones:
/// without CONFLICT text the existing policy has no clause to analyze.
#[doc(hidden)]
pub fn may_have_insert_conflict(sql: &str) -> bool {
    may_have_insert(sql)
        && sql
            .as_bytes()
            .windows(b"conflict".len())
            .any(|word| word.eq_ignore_ascii_case(b"conflict"))
}

pub fn analyze_conflict_inserts(sql: &str) -> Result<Vec<SqlConflictInsertFact>> {
    analyze_conflict_inserts_with_binds(sql, &[])
}

/// `binds` are the `(line, column)` positions of identifiers recovered from template
/// interpolations; only those identifiers count as bound values.
pub fn analyze_conflict_inserts_with_binds(
    sql: &str,
    binds: &[(u32, u32)],
) -> Result<Vec<SqlConflictInsertFact>> {
    let raw = raw_conflicts(sql)?;
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    let sanitized = sanitize(sql, &raw);
    let statements = parse_postgres_sql(&sanitized)?;
    let mut raw = raw.into_iter();
    let mut inserts = Vec::new();
    for statement in &statements {
        collect_statement(statement, &mut raw, binds, &mut inserts)?;
    }
    if raw.next().is_some() {
        bail!("could not align ON CONFLICT clauses with INSERT statements");
    }
    Ok(inserts)
}

fn analyze_insert(
    insert: &Insert,
    target: SqlConflictTarget,
    binds: &[(u32, u32)],
) -> Result<SqlConflictInsertFact> {
    let name = match &insert.table {
        TableObject::TableName(name) => name,
        _ => bail!("INSERT target is not a table name"),
    };
    let source = insert
        .source
        .as_deref()
        .map_or(SqlInsertSourceShape::default(), |query| {
            let expansion = unnest::expand_select_list(query.body.as_ref());
            let (select_list, unexpanded_wildcard) = match &expansion {
                unnest::SelectExpansion::Mapped(list) => (Some(list.clone()), false),
                unnest::SelectExpansion::UnexpandedWildcard => (None, true),
                unnest::SelectExpansion::Other => (None, false),
            };
            SqlInsertSourceShape {
                multi_row: query_is_potentially_multi_row(query, binds),
                cte_sources: Vec::new(),
                pinned_source: pinned::pinned_source(query, binds),
                select_list,
                unexpanded_wildcard,
                order: query.order_by.as_ref().and_then(canonical_order_keys),
                projections: projection_map(insert, &expansion),
                order_aliases: order_aliases(query.body.as_ref()),
                constant_projections: scope::constant_projections(query, binds),
                relations: scope::source_relations(query),
            }
        });
    Ok(SqlConflictInsertFact {
        table: name.to_string(),
        session_private: matches!(name.0.as_slice(), [.., schema, _]
            if schema.as_ident().is_some_and(|ident| crate::idents::ident_key(ident) == "pg_temp")),
        target,
        source,
    })
}

fn projection_map(
    insert: &Insert,
    expansion: &unnest::SelectExpansion,
) -> Option<BTreeMap<String, String>> {
    if insert.columns.is_empty() {
        return None;
    }
    let unnest::SelectExpansion::Mapped(list) = expansion else {
        return None;
    };
    if insert.columns.len() != list.len() {
        return None;
    }
    Some(
        insert
            .columns
            .iter()
            .zip(list)
            .map(|(column, expression)| {
                (column.to_string().to_ascii_lowercase(), expression.clone())
            })
            .collect(),
    )
}

fn order_aliases(body: &SetExpr) -> BTreeMap<String, String> {
    let SetExpr::Select(select) = body else {
        return BTreeMap::new();
    };
    select
        .projection
        .iter()
        .filter_map(|projection| {
            let SelectItem::ExprWithAlias { expr, alias } = projection else {
                return None;
            };
            Some((alias.value.to_ascii_lowercase(), expr.to_string()))
        })
        .collect()
}
