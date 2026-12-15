use super::finding::{matches_configured_relation, relation_width};
use super::StarPolicy;
use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_sql::idents::parse_relation_identity;
use no_mistakes_postgres_sql::statements::{SqlStarProjectionFact, SqlStarTargetKind};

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
            scope_relations,
            scope_explicit_columns,
            has_opaque_scope_relation,
        } => {
            let matched = (!star.relation.is_empty()).then_some(star.relation.as_str());
            resolve_parenthesized_ident(
                &ParenthesizedIdentQuery {
                    ident,
                    matched_relation: matched,
                    scope_relations,
                    scope_explicit_columns,
                    has_opaque_scope_relation: *has_opaque_scope_relation,
                    kind,
                },
                opts,
                catalog,
            )
        }
    }
}

pub(super) struct ParenthesizedIdentQuery<'a> {
    pub(super) ident: &'a str,
    pub(super) matched_relation: Option<&'a str>,
    pub(super) scope_relations: &'a [String],
    pub(super) scope_explicit_columns: &'a [String],
    pub(super) has_opaque_scope_relation: bool,
    pub(super) kind: &'a str,
}

pub(super) fn resolve_parenthesized_ident(
    query: &ParenthesizedIdentQuery<'_>,
    opts: &StarPolicy,
    catalog: &SchemaCatalog,
) -> ResolvedStarTarget {
    let mut matched_targets: Vec<Option<String>> = Vec::new();
    let mut any_unknown_relation = false;

    for rel in query.scope_relations {
        if let Some(cols) = catalog.relation_columns(rel) {
            for col in cols {
                if column_matches(&col.name, query.ident) {
                    matched_targets.push(resolve_known_relation(&col.data_type, opts, catalog));
                }
            }
        } else if let Some(builtin) = catalog.builtin_relation(rel) {
            for &col in builtin.columns {
                if column_matches(col, query.ident) {
                    matched_targets.push(None);
                }
            }
        } else {
            any_unknown_relation = true;
        }
    }

    if !matched_targets.is_empty() {
        let first = &matched_targets[0];
        if matched_targets.iter().all(|target| target == first) {
            return match first {
                Some(rel) => ResolvedStarTarget::Relation(rel.clone()),
                None => ResolvedStarTarget::NonTableColumn,
            };
        }
        return uncertain_ident(query.kind, query.ident);
    }

    if query
        .scope_explicit_columns
        .iter()
        .any(|col| col == query.ident)
    {
        return uncertain_ident(query.kind, query.ident);
    }

    if !any_unknown_relation && !query.has_opaque_scope_relation {
        if let Some(rel) = query.matched_relation {
            return ResolvedStarTarget::Relation(rel.to_string());
        }
        return ResolvedStarTarget::Uncertain(format!(
            "unknown-row-wildcard: {} references `({}).*`, which does not match any visible relation or known column; list explicit columns",
            query.kind, query.ident
        ));
    }

    uncertain_ident(query.kind, query.ident)
}

fn uncertain_ident(kind: &str, ident: &str) -> ResolvedStarTarget {
    ResolvedStarTarget::Uncertain(format!(
        "unknown-row-wildcard: {kind} on `({ident}).*` cannot distinguish a relation alias from a same-named column without complete catalog column evidence for all visible relations; list explicit columns",
    ))
}

fn column_matches(col_name: &str, ident: &str) -> bool {
    col_name == ident
        || parse_relation_identity(col_name).is_some_and(|normalized| normalized == ident)
}

pub(super) fn resolve_known_relation(
    name: &str,
    opts: &StarPolicy,
    catalog: &SchemaCatalog,
) -> Option<String> {
    let raw = name.trim();
    if raw.is_empty() {
        return None;
    }
    let normalized = parse_relation_identity(raw);
    for candidate in std::iter::once(raw).chain(normalized.as_deref()) {
        if let Some(table) = catalog.relation(candidate) {
            return Some(table.name.clone());
        }
        if let Some(view) = catalog.view_relation(candidate) {
            return Some(view.name.clone());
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
