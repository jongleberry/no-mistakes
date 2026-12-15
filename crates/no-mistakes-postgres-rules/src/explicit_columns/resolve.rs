mod catalog;

use super::StarPolicy;
use catalog::column_matches;
pub(super) use catalog::resolve_known_relation;
use no_mistakes_postgres_engine::{CatalogCoverage, SchemaCatalog};
use no_mistakes_postgres_sql::schema_state::is_builtin_format_type;
use no_mistakes_postgres_sql::statements::{SqlStarProjectionFact, SqlStarTargetKind};

#[derive(PartialEq, Eq)]
pub(super) enum ResolvedStarTarget {
    Relation(String),
    NonTableColumn,
    Uncertain(String),
}

pub(super) fn resolve_star_target(
    star: &SqlStarProjectionFact,
    kind: &str,
    opts: &StarPolicy,
    catalog: &SchemaCatalog,
) -> ResolvedStarTarget {
    match &star.target_kind {
        SqlStarTargetKind::RelationUnlessColumns(names) => {
            if names.iter().all(|name| {
                let mut targets = Vec::new();
                !collect_relation_column_matches(&star.relation, name, opts, catalog, &mut targets)
                    && targets.len() == 1
            }) {
                ResolvedStarTarget::NonTableColumn
            } else {
                ResolvedStarTarget::Relation(star.relation.clone())
            }
        }
        SqlStarTargetKind::Relation => ResolvedStarTarget::Relation(star.relation.clone()),
        SqlStarTargetKind::StaticCast => resolve_known_relation(&star.relation, opts, catalog)
            .map_or_else(
                || {
                    ResolvedStarTarget::Uncertain(format!(
                        "unknown-row-wildcard: {kind} casts to `{}` which is not a known relation in the schema catalog; list explicit columns or add the relation to the catalog",
                        star.relation
                    ))
                },
                ResolvedStarTarget::Relation,
            ),
        SqlStarTargetKind::UnrecognizedExpr => ResolvedStarTarget::Uncertain(format!(
            "unknown-row-wildcard: {kind} expands a row expression whose columns cannot be determined statically; expand a known relation or list explicit columns",
        )),
        SqlStarTargetKind::ParenthesizedIdent {
            ident,
            scope_levels,
            matched_local_non_base,
        } => {
            let matched = (!star.relation.is_empty()).then_some(star.relation.as_str());
            let levels: Vec<_> = scope_levels
                .iter()
                .map(|level| ScopeLevelRef {
                    relations: &level.relations,
                    explicit_columns: &level.explicit_columns,
                    has_opaque: level.has_opaque,
                })
                .collect();
            resolve_parenthesized_ident(
                &ParenthesizedIdentQuery {
                    ident,
                    matched_relation: matched,
                    scope_levels: &levels,
                    matched_local_non_base: *matched_local_non_base,
                    kind,
                },
                opts,
                catalog,
            )
        }
    }
}

pub(super) struct ScopeLevelRef<'a> {
    pub(super) relations: &'a [String],
    pub(super) explicit_columns: &'a [String],
    pub(super) has_opaque: bool,
}

pub(super) struct ParenthesizedIdentQuery<'a> {
    pub(super) ident: &'a str,
    pub(super) matched_relation: Option<&'a str>,
    pub(super) scope_levels: &'a [ScopeLevelRef<'a>],
    pub(super) matched_local_non_base: bool,
    pub(super) kind: &'a str,
}

pub(super) fn resolve_parenthesized_ident(
    query: &ParenthesizedIdentQuery<'_>,
    opts: &StarPolicy,
    catalog: &SchemaCatalog,
) -> ResolvedStarTarget {
    for level in query.scope_levels {
        let mut matched_targets = Vec::new();
        let mut any_unknown_relation = false;
        for rel in level.relations {
            any_unknown_relation |= collect_relation_column_matches(
                rel,
                query.ident,
                opts,
                catalog,
                &mut matched_targets,
            );
        }
        if level.explicit_columns.iter().any(|col| col == query.ident)
            || any_unknown_relation
            || level.has_opaque
        {
            return uncertain_ident(query.kind, query.ident);
        }
        if let Some(first) = matched_targets.pop() {
            if matched_targets.iter().all(|target| *target == first) {
                return first;
            }
            return uncertain_ident(query.kind, query.ident);
        }
    }

    if query.matched_local_non_base {
        return ResolvedStarTarget::NonTableColumn;
    }

    if let Some(rel) = query.matched_relation {
        return ResolvedStarTarget::Relation(rel.to_string());
    }
    ResolvedStarTarget::Uncertain(format!(
        "unknown-row-wildcard: {} references `({}).*`, which does not match any visible relation or known column; list explicit columns",
        query.kind, query.ident
    ))
}

fn collect_relation_column_matches(
    rel: &str,
    ident: &str,
    opts: &StarPolicy,
    catalog: &SchemaCatalog,
    matched_targets: &mut Vec<ResolvedStarTarget>,
) -> bool {
    if let Some(table) = catalog.relation(rel) {
        let incomplete = !catalog.has_column_inventory(&table.name)
            || catalog.skipped().columns(&table.name).is_some();
        let cols = table
            .columns
            .iter()
            .map(|c| (c.name.as_str(), c.data_type.as_str()));
        scan_relation_columns(ident, opts, catalog, cols, matched_targets);
        return incomplete;
    }
    if let Some(view) = catalog.view_relation(rel) {
        let Some(cols) = &view.columns else {
            return true;
        };
        let iter = cols
            .iter()
            .map(|(name, col)| (name.as_str(), col.data_type.as_str()));
        scan_relation_columns(ident, opts, catalog, iter, matched_targets);
        return false;
    }
    if let Some(cols) = catalog.runtime_table_columns(rel) {
        let iter = cols.iter().map(|c| (c.name.as_str(), c.data_type.as_str()));
        scan_relation_columns(ident, opts, catalog, iter, matched_targets);
        return false;
    }
    if let Some(builtin) = catalog.builtin_relation(rel) {
        for &col in builtin.columns {
            if column_matches(col, ident) {
                matched_targets.push(ResolvedStarTarget::NonTableColumn);
            }
        }
        return false;
    }
    true
}

fn scan_relation_columns<'a>(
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

fn uncertain_ident(kind: &str, ident: &str) -> ResolvedStarTarget {
    ResolvedStarTarget::Uncertain(format!(
        "unknown-row-wildcard: {kind} on `({ident}).*` cannot distinguish a relation alias from a same-named column without complete catalog column evidence for all visible relations; list explicit columns",
    ))
}
