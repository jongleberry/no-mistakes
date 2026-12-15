use super::super::finding::{matches_configured_relation, relation_width};
use super::super::StarPolicy;
use super::ResolvedStarTarget;
use no_mistakes_postgres_engine::{CatalogCoverage, SchemaCatalog};
use no_mistakes_postgres_sql::idents::parse_relation_identity;
use no_mistakes_postgres_sql::schema_state::is_builtin_format_type;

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
