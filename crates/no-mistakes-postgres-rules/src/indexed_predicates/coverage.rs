use super::{CatalogTable, IndexFilter, Probe};
use no_mistakes_postgres_sql::statement_facts::index_filter::Kind;
// A constraint alone proves a lookup only when its backing index is absent
// from the inventory. Otherwise evaluate that index like any alternative.
fn implicit_key(table: &CatalogTable, column: &str) -> bool {
    let leads = |cols: &[String]| cols.first().is_some_and(|c| c == column);
    if table.primary_key.as_deref().is_some_and(leads) && !table.indexes.iter().any(|i| i.primary) {
        return true;
    }
    table.unique_constraints.iter().any(|c| {
        leads(&c.columns)
            && !table.indexes.iter().any(|i| {
                i.name == c.name
                    || (i.constraint_backed
                        && i.unique
                        && i.keys
                            .iter()
                            .map(|k| k.column.as_ref())
                            .eq(c.columns.iter().map(Some)))
            })
    })
}

pub(super) fn coverage(table: &CatalogTable, filter: &IndexFilter, probe: &Probe) -> Option<bool> {
    if matches!(probe.kind, Kind::Equality | Kind::Range | Kind::Null)
        && probe
            .column
            .as_ref()
            .is_some_and(|col| implicit_key(table, col))
    {
        return Some(true);
    }
    let mut result = Some(false);
    for index in &table.indexes {
        if !(index.migration_lookup_proof || (index.valid && index.ready && index.live)) {
            continue;
        }
        let Some(key) = index.keys.first() else {
            continue;
        };
        let matches = match &probe.column {
            Some(column) => key.column.as_ref() == Some(column),
            None => equivalent(&key.expression, &probe.key),
        };
        if !matches {
            continue;
        }
        if index.predicate.is_some() {
            let Some(terms) = &index.predicate_terms else {
                result = None;
                continue;
            };
            if !terms
                .iter()
                .all(|term| filter.conditions.iter().any(|c| equivalent(term, c)))
            {
                continue;
            }
        }
        let ty = probe
            .column
            .as_ref()
            .and_then(|c| table.columns.iter().find(|col| col.name == *c))
            .map(|col| col.data_type.as_str());
        match supports(&index.access_method, key, probe.kind, ty) {
            Some(true) => return Some(true),
            None => result = None,
            Some(false) => {}
        }
    }
    result
}

fn supports(
    method: &str,
    key: &no_mistakes_postgres_engine::CatalogIndexKey,
    kind: Kind,
    ty: Option<&str>,
) -> Option<bool> {
    use Kind::{Equality, Null, Range};
    if kind == Null {
        return match method {
            "btree" => Some(true),
            "hash" => Some(false),
            _ => None,
        };
    }
    if matches!(method, "btree" | "hash") && !key.lookup_collation? {
        return Some(false);
    }
    let class = key
        .opclass
        .as_deref()
        .map(|c| c.strip_prefix("pg_catalog.").unwrap_or(c));
    let ty = ty.unwrap_or_default();
    if class.is_some_and(|c| c.contains('.')) {
        return None;
    }
    match method {
        "btree" if kind == Range => key.lookup_ordering.then_some(true),
        "btree" | "hash" => Some(kind == Equality),
        "brin" if key.collation.is_none() => brin_supports(ty, class, kind).then_some(true),
        "gin" => gin_supports(ty, class, kind).then_some(true),
        "gist" if ty == "inet" && class == Some("inet_ops") && matches!(kind, Equality | Range) => {
            Some(true)
        }
        _ => None,
    }
}

fn equivalent(a: &str, b: &str) -> bool {
    use no_mistakes_postgres_sql::expression_index::tokens;
    a == b || tokens(a).is_some_and(|left| tokens(b).as_ref() == Some(&left))
}

// A known built-in minmax class supports ordinary comparisons. Other
// classes need operator-family evidence that the catalog does not carry.
fn brin_supports(ty: &str, class: Option<&str>, kind: Kind) -> bool {
    matches!(kind, Kind::Equality | Kind::Range)
        && matches!(
            ty,
            "date"
                | "timestamp"
                | "timestamp without time zone"
                | "timestamp with time zone"
                | "timestamptz"
                | "smallint"
                | "integer"
                | "bigint"
                | "text"
                | "boolean"
                | "numeric"
        )
        && class.is_none_or(|c| c.ends_with("_minmax_ops") || c.ends_with("_minmax_multi_ops"))
}

fn gin_supports(ty: &str, class: Option<&str>, kind: Kind) -> bool {
    use Kind::{Array, Contains, Equality, JsonKey};
    match (ty, class) {
        ("jsonb", None | Some("jsonb_ops")) => matches!(kind, Contains | JsonKey),
        ("jsonb", Some("jsonb_path_ops")) => kind == Contains,
        (_, None | Some("array_ops")) if ty.ends_with("[]") => {
            matches!(kind, Equality | Array | Contains)
        }
        _ => false,
    }
}
