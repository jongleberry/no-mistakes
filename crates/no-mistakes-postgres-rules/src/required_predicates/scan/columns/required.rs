mod joined;
use super::{
    table_matches, Occurrence, Proof, SchemaCatalog, SqlRelationPredicateFact, SqlSelectFact,
};
use crate::required_predicates::scan::{sql_finding, Finding};
use crate::required_predicates::CompiledRelation;
use no_mistakes_postgres_engine::SqlResidualReason;
use no_mistakes_postgres_sql::required_column::required_column;
use no_mistakes_postgres_sql::SqlNullColumn;
use std::collections::BTreeSet;

/// What one statement filters by: its table instances and its predicate text.
pub(in super::super) struct Read<'a> {
    relations: &'a [SqlRelationPredicateFact],
    predicate_sql: &'a str,
    occurrence: Option<usize>,
    /// Every name the statement of an `UPDATE` or `DELETE` uses.
    write_names: Option<&'a BTreeSet<String>>,
}

impl<'a> Read<'a> {
    pub(in super::super) fn select(select: &'a SqlSelectFact) -> Self {
        Self {
            relations: &select.relations,
            predicate_sql: &select.predicate_sql,
            occurrence: None,
            write_names: None,
        }
    }

    /// Keep peers available for catalog ownership while judging just this alias.
    pub(in super::super) fn at(mut self, index: usize) -> Self {
        self.occurrence = Some(index);
        self
    }

    /// The relation instances of one `UPDATE` or `DELETE`.
    pub(in super::super) fn write(group: &'a [SqlRelationPredicateFact]) -> Self {
        let write = group.first().and_then(|r| r.write.as_ref());
        Self {
            relations: group,
            predicate_sql: write.map_or("", |(predicate, _)| predicate),
            occurrence: None,
            write_names: write.map(|(_, names)| names.as_ref()),
        }
    }
}

/// The textual `require` fragments of `configured` that `read` does not include.
pub(in super::super) fn textual_require(
    file: &str,
    read: &Read<'_>,
    configured: &CompiledRelation,
    line: usize,
    catalog: Option<&SchemaCatalog>,
) -> Vec<Finding> {
    configured
        .require
        .iter()
        .filter_map(|required| {
            let proof = predicate_proof(read, &configured.table, required, catalog);
            if proof == Proof::Present {
                return None;
            }
            let finding = sql_finding(
                file,
                line.max(1),
                &format!(
                    "queries against {} must include `{}`{}",
                    configured.table,
                    required,
                    equality_hint(read.predicate_sql, required)
                ),
                Some(configured.table.as_str()),
                None,
            );
            Some(Finding {
                finding,
                uncertain_subcheck: (proof == Proof::NeedsCatalog).then(|| {
                    (
                        format!("relation:{}:predicate:{required}", configured.table),
                        SqlResidualReason::MissingRelationCatalog,
                    )
                }),
            })
        })
        .collect()
}

/// For `SELECT` queries, an equality on a column that must be `IS NULL` selects
/// exactly the non-NULL rows the requirement excludes, so it never satisfies the
/// requirement. Explain the right fix instead of weakening the rule. (For writes,
/// `predicate_proof` passes whenever `write_names` contains the column.)
fn equality_hint(predicate_sql: &str, required: &str) -> String {
    let required = normalize(required);
    let Some(column) = required.strip_suffix(" is null") else {
        return String::new();
    };
    let sql = normalize(predicate_sql);
    if !(sql.contains(&format!("{column} = ")) || sql.contains(&format!("{column} in "))) {
        return String::new();
    }
    format!(
        "; an equality on `{column}` selects only rows where it is not NULL, which `{required}` excludes. If this query intentionally reads those rows, add `requireColumns: [{column}]` instead of `require`, or suppress with `no-mistakes-disable-next-line postgres-required-predicates` and a reason"
    )
}

fn normalize(sql: &str) -> String {
    sql.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

pub(in super::super) fn predicate_proof(
    read: &Read<'_>,
    table: &str,
    required: &str,
    catalog: Option<&SchemaCatalog>,
) -> Proof {
    // A write is reported only when it never names the column: claims, restores
    // and purges are right in too many spellings to judge one by one.
    if let (Some(names), Some(column)) = (read.write_names, required_column(required)) {
        return Proof::known(names.contains(&column));
    }
    let needle = normalize(required);
    if let Some(column) = needle.strip_suffix(" is null").filter(|name| {
        !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    }) {
        let mut result = None;
        for (index, relation) in read.relations.iter().enumerate() {
            if read.occurrence.is_some_and(|i| i != index) || !table_matches(&relation.table, table)
            {
                continue;
            }
            let direct = relation.null_columns.iter().any(|(test, proven)| {
                let occurrence = occurrence(read.relations, index, test, catalog);
                occurrence.physical_name(&test.name) == Some(column)
                    && (*proven
                        || catalog.is_some_and(|c| owns_column(read.relations, index, test, c)))
            });
            let proof = if direct {
                Proof::Present
            } else {
                joined::proof(relation, column, catalog)
            };
            result = Some(proof.min(result.unwrap_or(Proof::Present)));
        }
        if let Some(proof) = result {
            return proof;
        }
    }
    Proof::known(normalize(read.predicate_sql).contains(&needle))
}

fn occurrence<'a>(
    relations: &'a [SqlRelationPredicateFact],
    index: usize,
    test: &SqlNullColumn,
    catalog: Option<&SchemaCatalog>,
) -> Occurrence<'a> {
    if test.before_join_alias {
        Occurrence::new(&relations[index], catalog)
    } else {
        Occurrence::with_null_join(relations, index, catalog)
    }
}

fn owns_column(
    relations: &[SqlRelationPredicateFact],
    index: usize,
    test: &SqlNullColumn,
    catalog: &SchemaCatalog,
) -> bool {
    if let Some(qualified) = &test.qualified_relation {
        // A schemaless bare key is a lookup fallback, not evidence of identity.
        if catalog.table(qualified).is_none() && catalog.declared_schema().is_none() {
            return false;
        }
        return catalog
            .relation(&relations[index].table)
            .zip(catalog.relation(qualified))
            .is_some_and(|(source, referenced)| source.name == referenced.name);
    }
    relations.iter().enumerate().all(|(other, _)| {
        if other != index
            && test
                .join_peers
                .as_ref()
                .is_some_and(|peers| !peers.contains(&other))
        {
            return true;
        }
        occurrence(relations, other, test, Some(catalog)).has_column(catalog, &test.name)
            == Some(other == index)
    })
}
