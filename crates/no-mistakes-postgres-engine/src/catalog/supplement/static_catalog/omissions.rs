use crate::catalog::{from_state::format_relation_key, names::split_key, SchemaCatalog};
use no_mistakes_postgres_sql::{
    CategoryCoverage, SchemaCoverageCategory as Category, SchemaProvenance, SchemaState,
};
use std::collections::{BTreeMap, BTreeSet};

const QUERY_CATEGORIES: [Category; 4] = [
    Category::Columns,
    Category::Constraints,
    Category::Indexes,
    Category::Partitions,
];

pub(super) fn local_index_removals(
    state: &SchemaState,
    omitted: &BTreeSet<(String, String)>,
) -> BTreeSet<(String, String)> {
    let mut local = omitted
        .iter()
        .filter(|key| {
            state.relations.get(*key).is_some_and(|relation| {
                relation.coverage.index_removals_only()
                    && relation.coverage.columns.is_proven()
                    && relation.coverage.constraints.is_proven()
                    && relation.coverage.partitions.is_proven()
            })
        })
        .cloned()
        .collect::<BTreeSet<_>>();
    if local.is_empty() {
        return local;
    }
    for gap in &state.opaque_statements {
        if let Some(key) = &gap.target {
            if gap.categories.iter().any(|cat| {
                QUERY_CATEGORIES.contains(cat)
                    && (*cat != Category::Indexes || gap.query_catalog_only)
            }) {
                local.remove(key);
            }
        }
    }
    local
}

pub(super) fn collect(
    state: &SchemaState,
    catalog: &SchemaCatalog,
    schema: Option<&str>,
) -> BTreeMap<String, BTreeSet<SchemaProvenance>> {
    let mut omitted: BTreeMap<_, BTreeSet<_>> = catalog
        .skipped
        .relation_names()
        .filter_map(|key| {
            let (owner, name) = split_key(key);
            let owner = owner.or_else(|| schema.map(str::to_owned))?;
            Some(((owner, name), BTreeSet::new()))
        })
        .collect();
    for statement in &state.opaque_statements {
        if !statement
            .categories
            .iter()
            .any(|cat| QUERY_CATEGORIES.contains(cat))
        {
            continue;
        }
        if let Some(sites) = statement
            .target
            .as_ref()
            .and_then(|key| omitted.get_mut(key))
        {
            sites.insert(SchemaProvenance::new(&statement.file, statement.line));
        }
    }
    omitted
        .into_iter()
        .map(|((owner, name), mut sites)| {
            let qualified = format_relation_key(&owner, &name, None);
            if let Some(relation) = state.relations.get(&(owner, name)) {
                for category in QUERY_CATEGORIES {
                    if let CategoryCoverage::Unknown { file, line, .. } =
                        relation.coverage.category(category)
                    {
                        sites.insert(SchemaProvenance::new(file, *line));
                    }
                }
                if sites.is_empty() {
                    let site = &relation.provenance;
                    sites.insert(SchemaProvenance::new(&site.file, site.line));
                }
            }
            (qualified, sites)
        })
        .collect()
}
