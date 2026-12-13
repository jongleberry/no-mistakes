use crate::catalog::names::split_name;
use crate::catalog::projection_cache::RecoveredView;
use crate::catalog::snapshot::Snapshot;
use no_mistakes_postgres_sql::schema_state::view_query_evidence;
use no_mistakes_postgres_sql::usage::SqlCatalogUsage;
use no_mistakes_postgres_sql::{SchemaRelation, SchemaView};
use std::collections::{BTreeMap, BTreeSet};

mod renamed;

#[cfg(test)]
mod conditional_source_tests;
#[cfg(test)]
mod creation_tests;

pub(super) fn recovered_definition(
    view: &SchemaView,
    relation: &SchemaRelation,
    definition: &str,
    snapshot: &Snapshot,
) -> Option<(String, RecoveredView)> {
    let pg_catalog_relations = snapshot
        .search_path_evidence
        .get("pg_catalog")
        .and_then(Option::as_ref);
    let mut authored = view_query_evidence(
        &view.definition,
        None,
        None,
        view.natural_join_columns.as_ref(),
    )?;
    // In an unscoped projection, bare names can be ambiguous when the cached query is used.
    let default_source_schema = snapshot
        .schema
        .is_none()
        .then_some(relation.schema.as_str());
    let mut observed = view_query_evidence(
        definition,
        pg_catalog_relations,
        default_source_schema,
        None,
    )?;
    let observed_relations = observed
        .relations
        .into_iter()
        .map(|source| {
            (
                source.schema.unwrap_or_else(|| relation.schema.clone()),
                source.name,
            )
        })
        .collect::<BTreeSet<_>>();
    let bindings = matching_relations(view, &observed_relations, snapshot)?;
    view.reconcile_projection(&mut authored, &observed.query, &observed_relations)?;
    let authored_columns = view
        .direct_column_reads()
        .unwrap_or(&authored.usage.columns);
    let matching_columns = if bindings.renames.is_empty() && view.natural_join_columns.is_none() {
        authored_columns == &observed.usage.columns
    } else {
        renamed::matching_reads(
            &authored.query,
            &observed.query,
            &relation.schema,
            &bindings,
            authored_columns,
            &mut observed.usage.columns,
            snapshot,
        )?
    };
    let only_system_relations = !observed_relations.is_empty()
        && observed_relations
            .iter()
            .all(|(schema, _)| schema == "pg_catalog");
    let same_system_read_exclusion = !only_system_relations
        || authored.has_routine_reads(view) != observed.usage.functions.is_empty();
    (same_system_read_exclusion
        && matching_columns
        && wildcard_reads(&authored.usage, &relation.schema, &bindings)
            == wildcard_reads(&observed.usage, &relation.schema, &Bindings::default()))
    .then(|| {
        (
            observed
                .qualified_definition
                .unwrap_or_else(|| definition.to_owned()),
            RecoveredView {
                query: observed.query,
                reads: observed.usage,
            },
        )
    })
}

type RelationKey = (String, String);

#[derive(Default)]
struct Bindings<'a> {
    schemas: BTreeMap<&'a str, &'a str>,
    renames: BTreeMap<RelationKey, RelationKey>,
    row_sources: BTreeSet<RelationKey>,
    filter_owners: BTreeMap<String, RelationKey>,
}

fn matching_relations<'a>(
    view: &SchemaView,
    observed: &'a BTreeSet<(String, String)>,
    snapshot: &Snapshot,
) -> Option<Bindings<'a>> {
    let mut bindings = Bindings::default();
    let mut matched = BTreeSet::new();
    for source in &view.dependencies {
        let actual = if let Some(exact) = observed.get(source) {
            exact
        } else {
            let rename = view.conditional_renames().iter().find(|candidate| {
                &candidate.source == source && observed.contains(&candidate.destination)
            })?;
            if rename.unshadowed_row_names {
                bindings.row_sources.insert(rename.destination.clone());
            }
            bindings
                .renames
                .insert(source.clone(), rename.destination.clone());
            observed.get(&rename.destination)?
        };
        if !matched.insert(actual) {
            return None;
        }
    }
    for source in view.unresolved_relations() {
        let relation = if let Some(schema) = &source.schema {
            observed.get(&(schema.clone(), source.name.clone()))?
        } else {
            let relation = match_unqualified_source(
                &source.name,
                view.unresolved_source_path_for(&source.name)?,
                observed,
                snapshot,
            )?;
            bindings
                .schemas
                .insert(relation.1.as_str(), relation.0.as_str());
            relation
        };
        // Qualified and unqualified references can identify the same relation.
        matched.insert(relation);
    }
    bindings.filter_owners = renamed::filter_owners(view, &bindings);
    matched.into_iter().eq(observed.iter()).then_some(bindings)
}

fn match_unqualified_source<'a>(
    name: &str,
    path: &[String],
    observed: &'a BTreeSet<(String, String)>,
    snapshot: &Snapshot,
) -> Option<&'a (String, String)> {
    for schema in path {
        let relation = observed.get(&(schema.clone(), name.to_owned()));
        // Current application tables can postdate this view. Use its
        // stored references, except for system-namespace precedence.
        if relation.is_some() {
            return relation;
        }
        if schema == "pg_catalog"
            && snapshot
                .search_path_evidence
                .get(schema)
                .and_then(Option::as_ref)
                .map_or_else(|| name.starts_with("pg_"), |names| names.contains(name))
        {
            return None;
        }
    }
    None
}

fn wildcard_reads(
    usage: &SqlCatalogUsage,
    schema: &str,
    bindings: &Bindings<'_>,
) -> BTreeSet<(String, String)> {
    usage
        .wildcard_relations
        .iter()
        .map(|source| {
            let (owner, name) = split_name(source);
            let owner = owner.unwrap_or_else(|| {
                bindings
                    .schemas
                    .get(name.as_str())
                    .copied()
                    .unwrap_or(schema)
                    .to_owned()
            });
            let key = (owner, name);
            bindings.renames.get(&key).cloned().unwrap_or(key)
        })
        .collect()
}
