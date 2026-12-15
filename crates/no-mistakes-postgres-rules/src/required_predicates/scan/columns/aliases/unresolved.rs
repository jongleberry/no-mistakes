use super::Occurrence;
use no_mistakes_postgres_engine::{SchemaCatalog, SqlRelationPredicateFact};
use no_mistakes_postgres_sql::SqlInnerScopePredicateFact;
use std::collections::BTreeSet;

struct UnresolvedScope<'a> {
    constrained: &'a [String],
    unqualified: &'a [String],
    uncertain_unqualified: &'a [String],
    pending: &'a [(String, bool, Vec<String>)],
    join_scoped: &'a [(String, Vec<usize>, Vec<String>)],
    include_join_aliases: bool,
}

pub(in super::super) fn record_unresolved_aliases(
    relation: &SqlRelationPredicateFact,
    catalog: Option<&SchemaCatalog>,
    target: &Occurrence<'_>,
    uncertain: &mut BTreeSet<String>,
) -> bool {
    let scope = UnresolvedScope {
        constrained: &relation.constrained_columns,
        unqualified: &relation.unqualified_columns,
        uncertain_unqualified: &relation.uncertain_unqualified_columns,
        pending: &relation.pending_comparisons,
        join_scoped: &relation.join_scoped_columns,
        include_join_aliases: true,
    };
    record_unresolved_fields(relation, &scope, catalog, target, uncertain)
}

pub(in super::super) fn record_inner_unresolved_aliases(
    relation: &SqlRelationPredicateFact,
    inner: &SqlInnerScopePredicateFact,
    catalog: Option<&SchemaCatalog>,
    target: &Occurrence<'_>,
    uncertain: &mut BTreeSet<String>,
) -> bool {
    let scope = UnresolvedScope {
        constrained: &inner.constrained_columns,
        unqualified: &inner.unqualified_columns,
        uncertain_unqualified: &inner.uncertain_unqualified_columns,
        pending: &inner.pending_comparisons,
        join_scoped: &[],
        include_join_aliases: false,
    };
    record_unresolved_fields(relation, &scope, catalog, target, uncertain)
}

fn record_unresolved_fields(
    relation: &SqlRelationPredicateFact,
    scope: &UnresolvedScope<'_>,
    catalog: Option<&SchemaCatalog>,
    target: &Occurrence<'_>,
    uncertain: &mut BTreeSet<String>,
) -> bool {
    if !target.has_unresolved_aliases() {
        return false;
    }
    let mut alias_hit = false;
    let mut mark = |column: &str, check_catalog: bool| {
        if relation.column_aliases.iter().any(|alias| alias == column)
            || (scope.include_join_aliases && target.join.aliases().iter().any(|a| a == column))
        {
            alias_hit = true;
        } else if !check_catalog
            || catalog.is_none_or(|cat| target.has_column(cat, column) != Some(false))
        {
            uncertain.insert(column.to_owned());
        }
    };
    scope.constrained.iter().for_each(|c| mark(c, false));
    scope
        .unqualified
        .iter()
        .chain(scope.uncertain_unqualified)
        .for_each(|c| mark(c, catalog.is_some()));
    scope
        .pending
        .iter()
        .for_each(|(c, q, _)| mark(c, !*q && catalog.is_some()));
    scope
        .join_scoped
        .iter()
        .for_each(|(c, _, _)| mark(c, catalog.is_some()));
    alias_hit
}
