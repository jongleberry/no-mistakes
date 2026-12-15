use super::super::super::columns::{reconcile_type, TypeComparison};
use super::super::super::table::Comparison;
use crate::catalog::snapshot::{SnapshotColumn, SnapshotView};
use crate::catalog::CatalogViewColumn;
use no_mistakes_postgres_sql::schema_state::catalog_column_display;
use no_mistakes_postgres_sql::{SchemaColumn, SchemaCoverageCategory as Category, SchemaRelation};
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser, tokenizer::Token};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct TypeNormalizer {
    cache: BTreeMap<String, Option<String>>,
}

impl TypeNormalizer {
    pub(super) fn normalize(&mut self, rendered: &str) -> Option<&str> {
        if !rendered.starts_with("pg_catalog.") {
            return None;
        }
        if !self.cache.contains_key(rendered) {
            self.cache
                .insert(rendered.to_owned(), catalog_display_type(rendered));
        }
        self.cache.get(rendered).and_then(Option::as_deref)
    }

    fn equivalent(&mut self, proven: &str, observed: &str) -> bool {
        super::super::super::columns::equivalent_type(proven, observed)
            || self.normalize(proven) == Some(observed)
            || self.normalize(observed) == Some(proven)
    }
}

fn catalog_display_type(rendered: &str) -> Option<String> {
    if !rendered.starts_with("pg_catalog.") {
        return None;
    }
    let mut parser = Parser::new(&PostgreSqlDialect {})
        .try_with_sql(rendered)
        .ok()?;
    let data_type = parser.parse_data_type().ok()?;
    if parser.peek_token().token != Token::EOF {
        return None;
    }
    catalog_column_display(&data_type)
}

pub(super) fn reconcile_columns(
    relation: &SchemaRelation,
    baseline: &mut SnapshotView,
    candidate: &SnapshotView,
    scopes: (Option<&str>, Option<&str>),
    normalizer: &mut TypeNormalizer,
    context: &mut Comparison<'_>,
) -> BTreeSet<String> {
    let Some(observed) = &candidate.columns else {
        return BTreeSet::new();
    };
    let Some(proven) = &mut baseline.columns else {
        baseline.columns = Some(observed.clone());
        return BTreeSet::new();
    };
    let mut resolved = BTreeSet::new();
    if let Some(reconciled) = reconcile_layout(
        relation,
        proven,
        observed,
        scopes,
        normalizer,
        &mut resolved,
    ) {
        *proven = reconciled;
        resolved
    } else {
        context.record(
            ("view", None),
            Some(Category::Columns),
            &relation.provenance,
            "columns",
            proven,
            observed,
        );
        BTreeSet::new()
    }
}

fn reconcile_layout(
    relation: &SchemaRelation,
    replayed: &BTreeMap<String, CatalogViewColumn>,
    observed: &BTreeMap<String, CatalogViewColumn>,
    scopes: (Option<&str>, Option<&str>),
    normalizer: &mut TypeNormalizer,
    resolved: &mut BTreeSet<String>,
) -> Option<BTreeMap<String, CatalogViewColumn>> {
    if replayed.len() != observed.len() {
        return None;
    }
    // Projected aliases and CTEs retain the originating type lookup step.
    let contradictions = super::super::super::columns::bindings::contradictions(
        &relation.columns,
        |name| observed.get(name).map(|column| column.data_type.as_str()),
        scopes.0,
    );
    if !contradictions.is_empty() {
        return None;
    }
    relation
        .columns
        .iter()
        .map(|column| {
            let authored = replayed.get(&column.name)?;
            let supplied = observed.get(&column.name)?;
            if authored.ordinal_position != supplied.ordinal_position {
                return None;
            }
            let (data_type, comparison) = reconcile_column(
                column,
                &authored.data_type,
                &supplied.data_type,
                scopes,
                normalizer,
            )?;
            if column.type_uncertainty.is_some() && comparison == TypeComparison::Same {
                resolved.insert(column.name.clone());
            }
            Some((
                column.name.clone(),
                CatalogViewColumn {
                    data_type,
                    ordinal_position: authored.ordinal_position,
                },
            ))
        })
        .collect()
}

fn reconcile_column(
    column: &SchemaColumn,
    authored: &str,
    observed: &str,
    scopes: (Option<&str>, Option<&str>),
    normalizer: &mut TypeNormalizer,
) -> Option<(String, TypeComparison)> {
    if column.type_uncertainty.is_none() {
        return normalizer
            .equivalent(authored, observed)
            .then(|| (authored.to_owned(), TypeComparison::Same));
    }
    let mut replayed = SnapshotColumn {
        data_type: authored.to_owned(),
        type_uncertainty: column.type_uncertainty.clone(),
        ..SnapshotColumn::default()
    };
    let supplied = SnapshotColumn {
        data_type: observed.to_owned(),
        ..SnapshotColumn::default()
    };
    let comparison = reconcile_type(column, &mut replayed, &supplied, scopes);
    (comparison != TypeComparison::Different).then_some((replayed.data_type, comparison))
}

#[cfg(test)]
#[path = "column_type/tests.rs"]
mod tests;
