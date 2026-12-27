use no_mistakes_postgres_sql::{SqlCreateIndexMetadata, SqlIndexParam};
use std::collections::BTreeSet;
use std::path::Path;

pub struct LiveIndex<'a> {
    pub rel: String,
    pub path: &'a Path,
    pub index: &'a SqlCreateIndexMetadata,
}

pub fn is_redundant_prefix(shorter: &LiveIndex<'_>, longer: &LiveIndex<'_>) -> bool {
    if shorter.rel == longer.rel
        && shorter.index.line == longer.index.line
        && shorter.index.name == longer.index.name
    {
        return false;
    }
    matches!(
        coverage(shorter.index, longer.index, false),
        Some(Coverage::Prefix)
    )
}

/// The table identity an index belongs to: the PostgreSQL name of the relation
/// (quoted parts as written, unquoted parts in lower case) when extraction
/// recorded it, or the raw relation text when it did not.
pub fn table_identity(index: &SqlCreateIndexMetadata) -> &str {
    index.table_identity.as_deref().unwrap_or(&index.table_name)
}

// Prefer a wider index, then one that must stay, then the first name in a
// group of interchangeable indexes. Never tell users to drop each other's cover.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Coverage {
    Prefix,
    Protected,
    Twin(String),
}

pub(super) fn coverage(
    shorter: &SqlCreateIndexMetadata,
    longer: &SqlCreateIndexMetadata,
    protected: bool,
) -> Option<Coverage> {
    if shorter.unique
        || shorter.columns.is_empty()
        || shorter.columns.len() > longer.columns.len()
        || shorter.access_method != "btree"
        || longer.access_method != "btree"
        || shorter.predicate_key != longer.predicate_key
    {
        return None;
    }
    let prefix = shorter.columns.len() < longer.columns.len();
    // Prefixes rely on the written identity. Equal-key callers compare
    // within one catalog table or verify the replayed relation themselves.
    if prefix && table_identity(shorter) != table_identity(longer) {
        return None;
    }
    if !compatible_keys(shorter, longer, prefix || protected, false) {
        return None;
    }
    if prefix {
        return included_columns_subsumed(shorter, longer).then_some(Coverage::Prefix);
    }
    if shorter.name == longer.name {
        return None;
    }
    if protected || longer.unique {
        return included_columns_subsumed(shorter, longer).then_some(Coverage::Protected);
    }
    use no_mistakes_postgres_sql::idents::relation_suffix_name;
    let keep = relation_suffix_name(longer.name.as_deref()?);
    (keep < relation_suffix_name(shorter.name.as_deref()?)
        && shorter.include_columns == longer.include_columns)
        .then_some(Coverage::Twin(keep))
}

pub(super) fn same_key(left: &SqlIndexParam, right: &SqlIndexParam) -> bool {
    match (&left.name, &right.name) {
        (None, None) => left.expression == right.expression,
        _ => left.name == right.name,
    }
}

pub(super) fn compatible_keys(
    shorter: &SqlCreateIndexMetadata,
    longer: &SqlCreateIndexMetadata,
    protected: bool,
    allow_expressions: bool,
) -> bool {
    let reverse = shorter.columns.len() == 1 && (protected || longer.unique);
    shorter
        .columns
        .iter()
        .zip(&longer.columns)
        .all(|(left, right)| {
            (allow_expressions || left.name.is_some())
                && same_key(left, right)
                && compatible_index_param(left, right, reverse)
        })
}

fn compatible_index_param(left: &SqlIndexParam, right: &SqlIndexParam, reverse: bool) -> bool {
    let same_direction = btree_ordering(left) == btree_ordering(right);
    let same_null_placement = btree_nulls(left) == btree_nulls(right);
    left.opclass == right.opclass
        && ((same_direction && same_null_placement)
            || (reverse && !same_direction && !same_null_placement))
}

fn btree_ordering(param: &SqlIndexParam) -> &str {
    param.ordering.as_deref().unwrap_or("asc")
}

fn btree_nulls(param: &SqlIndexParam) -> &str {
    match param.nulls_ordering.as_deref() {
        Some(nulls) => nulls,
        None if btree_ordering(param) == "desc" => "first",
        None => "last",
    }
}

fn included_columns_subsumed(
    shorter: &SqlCreateIndexMetadata,
    longer: &SqlCreateIndexMetadata,
) -> bool {
    if shorter.include_columns.is_empty() {
        return true;
    }
    let longer_columns: BTreeSet<&str> = longer
        .columns
        .iter()
        .filter_map(|column| column.name.as_deref())
        .chain(longer.include_columns.iter().map(String::as_str))
        .collect();
    shorter
        .include_columns
        .iter()
        .all(|column| longer_columns.contains(column.as_str()))
}

pub fn describe_index(index: &SqlCreateIndexMetadata) -> String {
    index
        .raw_name
        .clone()
        .or_else(|| index.name.clone())
        .unwrap_or_else(|| {
            let columns = index
                .columns
                .iter()
                .map(|column| column.name.as_deref().unwrap_or("<expr>"))
                .collect::<Vec<_>>()
                .join(", ");
            format!("implicit index on ({columns})")
        })
}

// Matching expression text only establishes a candidate. Functions and
// operators can bind differently under different search paths.
pub(super) fn expression_pair(
    a: &SqlCreateIndexMetadata,
    b: &SqlCreateIndexMetadata,
    protected: bool,
) -> bool {
    !a.unique
        && a.name != b.name
        && a.access_method == "btree"
        && b.access_method == "btree"
        && a.predicate_key == b.predicate_key
        && a.columns.len() == b.columns.len()
        && a.columns.iter().any(|key| key.name.is_none())
        && compatible_keys(a, b, protected, true)
}
