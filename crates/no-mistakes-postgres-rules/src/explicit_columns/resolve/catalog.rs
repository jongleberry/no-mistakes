use super::super::finding::{matches_configured_relation, relation_width};
use super::super::StarPolicy;
use super::ResolvedStarTarget;
use no_mistakes_postgres_engine::{CatalogCoverage, SchemaCatalog};
use no_mistakes_postgres_sql::idents::parse_relation_identity;
use no_mistakes_postgres_sql::schema_state::is_builtin_format_type;
use no_mistakes_postgres_sql::statements::SqlStarColumnAliasedRelation;

pub(super) fn column_matches(col_name: &str, ident: &str) -> bool {
    col_name == ident
}

fn configured_or_canonical(candidate: &str, canonical: &str, opts: &StarPolicy) -> String {
    if opts
        .relations
        .iter()
        .any(|configured| matches_configured_relation(configured, candidate))
    {
        candidate.to_string()
    } else {
        canonical.to_string()
    }
}

pub(in crate::explicit_columns) fn resolve_known_relation(
    name: &str,
    opts: &StarPolicy,
    catalog: &SchemaCatalog,
) -> Option<String> {
    let raw = name.trim();
    if raw.is_empty() {
        return None;
    }
    let normalized = parse_relation_identity(raw);
    for candidate in normalized
        .as_deref()
        .into_iter()
        .chain(std::iter::once(raw))
    {
        if let Some(table) = catalog.relation(candidate) {
            return Some(configured_or_canonical(candidate, &table.name, opts));
        }
        if let Some(view) = catalog.view_relation(candidate) {
            return Some(configured_or_canonical(candidate, &view.name, opts));
        }
        if relation_width(catalog, candidate).is_some() {
            return Some(candidate.to_string());
        }
        if opts
            .relations
            .iter()
            .any(|configured| matches_configured_relation(configured, candidate))
        {
            return Some(normalized.clone().unwrap_or_else(|| raw.to_string()));
        }
    }
    None
}

pub(super) fn scan_column_aliased_relation(
    relation: &SqlStarColumnAliasedRelation,
    ident: &str,
    opts: &StarPolicy,
    catalog: &SchemaCatalog,
    out: &mut Vec<ResolvedStarTarget>,
) -> bool {
    let Some(columns) = ordered_relation_columns(catalog, &relation.relation) else {
        return true;
    };
    if relation.column_aliases.len() > columns.len() {
        return true;
    }
    let effective = columns
        .iter()
        .enumerate()
        .map(|(index, (name, data_type))| {
            let name = relation.column_aliases.get(index).unwrap_or(name);
            (name.as_str(), data_type.as_str())
        });
    scan_relation_columns(ident, opts, catalog, effective, out);
    false
}

fn ordered_relation_columns(
    catalog: &SchemaCatalog,
    relation: &str,
) -> Option<Vec<(String, String)>> {
    if let Some(table) = catalog.relation(relation) {
        if !catalog.has_column_inventory(&table.name)
            || catalog.skipped().columns(&table.name).is_some()
        {
            return None;
        }
        return exact_order(
            table
                .columns
                .iter()
                .map(|column| {
                    (
                        column.name.clone(),
                        column.data_type.clone(),
                        column.ordinal_position,
                    )
                })
                .collect(),
        );
    }
    if let Some(view) = catalog.view_relation(relation) {
        return exact_order(
            view.columns
                .as_ref()?
                .iter()
                .map(|(name, column)| {
                    (
                        name.clone(),
                        column.data_type.clone(),
                        column.ordinal_position,
                    )
                })
                .collect(),
        );
    }
    exact_order(
        catalog
            .runtime_table_columns(relation)?
            .iter()
            .map(|column| {
                (
                    column.name.clone(),
                    column.data_type.clone(),
                    column.ordinal_position,
                )
            })
            .collect(),
    )
}

fn exact_order(mut columns: Vec<(String, String, u32)>) -> Option<Vec<(String, String)>> {
    columns.sort_by_key(|(_, _, ordinal)| *ordinal);
    if columns.is_empty()
        || columns
            .iter()
            .enumerate()
            .any(|(index, (_, _, ordinal))| *ordinal as usize != index + 1)
    {
        return None;
    }
    Some(
        columns
            .into_iter()
            .map(|(name, data_type, _)| (name, data_type))
            .collect(),
    )
}

pub(super) fn scan_relation_columns<'a>(
    ident: &str,
    opts: &StarPolicy,
    catalog: &SchemaCatalog,
    cols: impl Iterator<Item = (&'a str, &'a str)>,
    out: &mut Vec<ResolvedStarTarget>,
) {
    for (name, data_type) in cols {
        if !column_matches(name, ident) {
            continue;
        }
        let base_type = data_type.strip_prefix("pg_catalog.").unwrap_or(data_type);
        let target = if let Some(rel) = resolve_known_relation(data_type, opts, catalog) {
            ResolvedStarTarget::Relation(rel)
        } else if catalog.has_skipped_relation(data_type)
            || (catalog.relation_coverage() != CatalogCoverage::Complete
                && !is_builtin_format_type(base_type))
        {
            ResolvedStarTarget::Uncertain(format!(
                "unknown-row-wildcard: `({ident}).*` may expand a relation of type `{data_type}` missing from the schema catalog; list explicit columns or supply the missing relation"
            ))
        } else {
            ResolvedStarTarget::NonTableColumn
        };
        out.push(target);
    }
}
