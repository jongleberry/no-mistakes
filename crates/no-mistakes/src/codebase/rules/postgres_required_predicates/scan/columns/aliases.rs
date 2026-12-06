use crate::codebase::postgres::{SchemaCatalog, SqlRelationPredicateFact};
use std::collections::BTreeSet;
use std::sync::Arc;

pub(super) struct Occurrence<'a> {
    relation: &'a SqlRelationPredicateFact,
    replaced: Option<Arc<[String]>>,
}

impl<'a> Occurrence<'a> {
    pub(super) fn new(
        relation: &'a SqlRelationPredicateFact,
        catalog: Option<&SchemaCatalog>,
    ) -> Self {
        let count = relation.column_aliases.len();
        let replaced = if count == 0 {
            None
        } else {
            catalog.and_then(|catalog| alias_layout(catalog, &relation.table, count))
        };
        Self { relation, replaced }
    }

    pub(super) fn has_unresolved_aliases(&self) -> bool {
        !self.relation.column_aliases.is_empty() && self.replaced.is_none()
    }

    pub(super) fn physical_name<'b>(&'b self, visible: &'b str) -> Option<&'b str> {
        if self.relation.column_aliases.is_empty() {
            return Some(visible);
        }
        let replaced = self.replaced.as_ref()?;
        if let Some(index) = self
            .relation
            .column_aliases
            .iter()
            .position(|alias| alias == visible)
        {
            return Some(&replaced[index]);
        }
        (!replaced[..self.relation.column_aliases.len()]
            .iter()
            .any(|name| name == visible))
        .then_some(visible)
    }

    pub(super) fn has_column(&self, catalog: &SchemaCatalog, visible: &str) -> Option<bool> {
        if self
            .relation
            .column_aliases
            .iter()
            .any(|alias| alias == visible)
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
        if let Some(table) = catalog.relation(name) {
            return Some(table.columns.iter().any(|info| info.name == column));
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

pub(super) fn known_columns(catalog: &SchemaCatalog, relation: &SqlRelationPredicateFact) -> bool {
    !Occurrence::new(relation, Some(catalog)).has_unresolved_aliases()
        && (catalog.relation(&relation.table).is_some()
            || catalog.view_column_names(&relation.table).is_some()
            || catalog.builtin_relation(&relation.table).is_some())
}

fn alias_layout(catalog: &SchemaCatalog, name: &str, count: usize) -> Option<Arc<[String]>> {
    if let Some(table) = catalog.relation(name) {
        let prefix = table.columns.get(..count)?;
        if table.columns.first()?.ordinal_position == 0
            || table
                .columns
                .windows(2)
                .any(|pair| pair[0].ordinal_position == pair[1].ordinal_position)
        {
            return None;
        }
        return Some(prefix.iter().map(|column| column.name.clone()).collect());
    }
    catalog
        .view_column_layout(name)
        .filter(|layout| layout.len() >= count)
}

pub(super) fn record_unresolved_aliases(
    relation: &SqlRelationPredicateFact,
    catalog: Option<&SchemaCatalog>,
    target: &Occurrence<'_>,
    uncertain: &mut BTreeSet<String>,
) -> bool {
    if !target.has_unresolved_aliases() {
        return false;
    }
    let mut alias_hit = false;
    let mut mark = |column: &str, check_catalog: bool| {
        if relation.column_aliases.iter().any(|alias| alias == column) {
            alias_hit = true;
        } else if !check_catalog
            || catalog.is_none_or(|cat| target.has_column(cat, column) != Some(false))
        {
            uncertain.insert(column.to_owned());
        }
    };
    for column in &relation.constrained_columns {
        mark(column, false);
    }
    for column in &relation.unqualified_columns {
        mark(column, catalog.is_some());
    }
    for column in &relation.uncertain_unqualified_columns {
        mark(column, catalog.is_some());
    }
    for (column, qualified, _) in &relation.pending_comparisons {
        mark(column, !*qualified && catalog.is_some());
    }
    alias_hit
}

pub(in super::super) fn unqualified_candidate(
    relation: &SqlRelationPredicateFact,
    catalog: &SchemaCatalog,
    required: &str,
) -> bool {
    let occurrence = Occurrence::new(relation, Some(catalog));
    relation
        .unqualified_columns
        .iter()
        .any(|column| occurrence.physical_name(column) == Some(required))
        || relation
            .pending_comparisons
            .iter()
            .any(|(column, qualified, rhs_idents)| {
                !*qualified
                    && occurrence.physical_name(column) == Some(required)
                    && rhs_idents
                        .iter()
                        .all(|ident| occurrence.has_column(catalog, ident) == Some(false))
            })
}
