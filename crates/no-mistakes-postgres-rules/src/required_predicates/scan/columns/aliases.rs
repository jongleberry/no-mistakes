mod unresolved;
pub(super) use unresolved::{record_inner_unresolved_aliases, record_unresolved_aliases};

use super::join_aliases::{resolve_join_prefix, JoinPrefix};
use no_mistakes_postgres_engine::{SchemaCatalog, SqlRelationPredicateFact};
use std::collections::BTreeSet;
use std::sync::Arc;

pub(super) struct Occurrence<'a> {
    relation: &'a SqlRelationPredicateFact,
    replaced: Option<Arc<[String]>>,
    join: JoinPrefix,
}

impl<'a> Occurrence<'a> {
    pub(super) fn new(
        relation: &'a SqlRelationPredicateFact,
        catalog: Option<&SchemaCatalog>,
    ) -> Self {
        Self::build(relation, catalog, JoinPrefix::None)
    }

    pub(super) fn with_join(
        relations: &'a [SqlRelationPredicateFact],
        index: usize,
        catalog: Option<&SchemaCatalog>,
    ) -> Self {
        let join = resolve_join_prefix(
            relations,
            index,
            catalog,
            relations[index].join_alias_columns.as_ref(),
        );
        Self::build(&relations[index], catalog, join)
    }

    pub(super) fn with_null_join(
        relations: &'a [SqlRelationPredicateFact],
        index: usize,
        catalog: Option<&SchemaCatalog>,
    ) -> Self {
        let join = resolve_join_prefix(
            relations,
            index,
            catalog,
            relations[index].null_join_columns.as_ref(),
        );
        Self::build(&relations[index], catalog, join)
    }

    fn build(
        relation: &'a SqlRelationPredicateFact,
        catalog: Option<&SchemaCatalog>,
        join: JoinPrefix,
    ) -> Self {
        let count = relation.column_aliases.len();
        let replaced = if count == 0 {
            None
        } else {
            catalog.and_then(|catalog| alias_layout(catalog, &relation.table, count))
        };
        Self {
            relation,
            replaced,
            join,
        }
    }

    pub(super) fn has_unresolved_aliases(&self) -> bool {
        (!self.relation.column_aliases.is_empty() && self.replaced.is_none())
            || self.join.has_unresolved()
    }

    pub(super) fn physical_name<'b>(&'b self, visible: &'b str) -> Option<&'b str> {
        let after_own = if self.relation.column_aliases.is_empty() {
            visible
        } else {
            let replaced = self.replaced.as_ref()?;
            if let Some(index) = self
                .relation
                .column_aliases
                .iter()
                .position(|alias| alias == visible)
            {
                &replaced[index]
            } else if replaced[..self.relation.column_aliases.len()]
                .iter()
                .any(|name| name == visible)
            {
                return None;
            } else {
                visible
            }
        };
        self.join.physical_name(after_own)
    }

    pub(super) fn has_column(&self, catalog: &SchemaCatalog, visible: &str) -> Option<bool> {
        if self
            .relation
            .column_aliases
            .iter()
            .any(|alias| alias == visible)
            || self.join.has_resolved_alias(visible)
        {
            return Some(true);
        }
        if self.has_unresolved_aliases() {
            return None;
        }
        let Some(column) = self.physical_name(visible) else {
            return Some(false);
        };
        let name = &self.relation.table;
        if let Some(columns) = catalog.relation_columns(name) {
            return Some(columns.iter().any(|info| info.name == column));
        }
        if let Some(names) = catalog.view_column_names(name) {
            return Some(names.contains(column));
        }
        catalog.builtin_relation(name)?.column_presence(column)
    }

    pub(super) fn has_version_dependent_columns(&self, catalog: &SchemaCatalog) -> bool {
        self.relation.column_aliases.is_empty()
            && catalog.builtin_relation(&self.relation.table).is_some()
    }
}

pub(super) fn uncertain_physical_names(target: &Occurrence<'_>) -> BTreeSet<String> {
    target
        .relation
        .uncertain_unqualified_columns
        .iter()
        .filter_map(|column| target.physical_name(column).map(str::to_owned))
        .collect()
}

pub(super) fn known_columns(catalog: &SchemaCatalog, relation: &SqlRelationPredicateFact) -> bool {
    !Occurrence::new(relation, Some(catalog)).has_unresolved_aliases()
        && (catalog.relation_columns(&relation.table).is_some()
            || catalog.view_column_names(&relation.table).is_some()
            || catalog.builtin_relation(&relation.table).is_some())
}

fn alias_layout(catalog: &SchemaCatalog, name: &str, count: usize) -> Option<Arc<[String]>> {
    super::join_aliases::full_column_layout(catalog, name)
        .filter(|layout| layout.len() >= count)
        .map(|layout| layout.into_iter().take(count).collect())
}

pub(in super::super) fn unqualified_candidate(
    relation: &SqlRelationPredicateFact,
    catalog: &SchemaCatalog,
    required: &str,
) -> bool {
    let occurrence = Occurrence::new(relation, Some(catalog));
    let matches_list = |unqualified: &[String], pending: &[(String, bool, Vec<String>)]| {
        unqualified
            .iter()
            .any(|column| occurrence.physical_name(column) == Some(required))
            || pending.iter().any(|(column, qualified, rhs_idents)| {
                !*qualified
                    && occurrence.physical_name(column) == Some(required)
                    && rhs_idents
                        .iter()
                        .all(|ident| occurrence.has_column(catalog, ident) == Some(false))
            })
    };
    matches_list(&relation.unqualified_columns, &relation.pending_comparisons)
        || relation
            .inner_scope_predicates
            .as_deref()
            .is_some_and(|inner| {
                matches_list(&inner.unqualified_columns, &inner.pending_comparisons)
            })
        || relation
            .join_scoped_columns
            .iter()
            .any(|(column, _, rhs_idents)| {
                occurrence.physical_name(column) == Some(required)
                    && rhs_idents
                        .iter()
                        .all(|ident| occurrence.has_column(catalog, ident) == Some(false))
            })
}
