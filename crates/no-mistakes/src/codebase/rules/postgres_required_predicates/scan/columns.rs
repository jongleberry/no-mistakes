use super::super::{CompiledOptions, PartitionExemption, RULE_ID};
use crate::codebase::postgres::{SchemaCatalog, SqlRelationPredicateFact, SqlSelectFact};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

pub(super) struct EffectiveColumns {
    pub(super) present: BTreeSet<String>,
    pub(super) uncertain: BTreeSet<String>,
}

pub(super) fn effective_columns(
    relations: &[SqlRelationPredicateFact],
    index: usize,
    catalog: Option<&SchemaCatalog>,
) -> EffectiveColumns {
    let relation = &relations[index];
    let mut columns = EffectiveColumns {
        present: relation.constrained_columns.iter().cloned().collect(),
        uncertain: BTreeSet::new(),
    };
    let Some(catalog) = catalog else {
        return columns;
    };
    for column in &relation.unqualified_columns {
        let mut version_dependent = false;
        let blocked = relations.iter().enumerate().any(|(other, peer)| {
            if other == index {
                return false;
            }
            match relation_has_column(catalog, &peer.table, column) {
                Some(present) => present,
                None if catalog.builtin_relation(&peer.table).is_some() => {
                    version_dependent = true;
                    false
                }
                None => true,
            }
        });
        if blocked {
            continue;
        }
        if !version_dependent {
            columns.present.insert(column.clone());
        } else if relation_has_column(catalog, &relation.table, column) != Some(false) {
            columns.uncertain.insert(column.clone());
        }
    }
    columns
}

pub(super) fn relation_has_column(
    catalog: &SchemaCatalog,
    relation: &str,
    column: &str,
) -> Option<bool> {
    if let Some(info) = catalog.relation(relation) {
        return Some(
            info.columns
                .iter()
                .any(|info| info.name.eq_ignore_ascii_case(column)),
        );
    }
    if let Some(names) = catalog.view_column_names(relation) {
        return Some(names.contains(column));
    }
    let builtin = catalog.builtin_relation(relation)?;
    builtin.column_presence(column)
}

fn known_columns(catalog: &SchemaCatalog, relation: &str) -> bool {
    catalog.relation(relation).is_some()
        || catalog.view_column_names(relation).is_some()
        || catalog.builtin_relation(relation).is_some()
}

pub(super) fn known_relation(catalog: &SchemaCatalog, relation: &str) -> bool {
    catalog.relation(relation).is_some()
        || catalog.view_relation(relation).is_some()
        || catalog.builtin_relation(relation).is_some()
}

pub(super) fn table_matches(left: &str, right: &str) -> bool {
    let right = right.trim().trim_matches('"');
    left.eq_ignore_ascii_case(right)
        || left
            .rsplit('.')
            .next()
            .is_some_and(|tail| tail.eq_ignore_ascii_case(right))
        || right
            .rsplit('.')
            .next()
            .is_some_and(|tail| left.eq_ignore_ascii_case(tail))
}

pub(super) fn exempt(table: &str, exemptions: &[PartitionExemption]) -> bool {
    exemptions
        .iter()
        .any(|entry| table_matches(table, &entry.table))
}

pub(super) fn textual_require(
    file: &str,
    select: &SqlSelectFact,
    opts: &CompiledOptions,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for relation in &opts.relations {
        if !select
            .tables
            .iter()
            .any(|table| table.eq_ignore_ascii_case(&relation.table))
        {
            continue;
        }
        for required in &relation.require {
            if !contains_predicate(&select.predicate_sql, required) {
                findings.push(sql_finding(
                    file,
                    select.line.max(1),
                    &format!(
                        "queries against {} must include `{}`{}",
                        relation.table,
                        required,
                        equality_hint(&select.predicate_sql, required)
                    ),
                    Some(relation.table.as_str()),
                    None,
                ));
            }
        }
    }
    findings
}

/// An equality on a column that must be `IS NULL` selects exactly the
/// non-NULL rows the requirement excludes, so it never satisfies the
/// requirement. Explain the right fix instead of weakening the rule.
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

pub(super) fn contains_predicate(haystack: &str, needle: &str) -> bool {
    normalize(haystack).contains(&normalize(needle))
}

fn normalize(sql: &str) -> String {
    sql.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

pub(super) fn import_for(relation: &SqlRelationPredicateFact, column: &str) -> String {
    match &relation.alias {
        Some(alias) => format!("{alias}.{column}"),
        None => format!("{}.{column}", relation.table),
    }
}

pub(super) fn sql_finding(
    file: &str,
    line: usize,
    message: &str,
    target: Option<&str>,
    import: Option<String>,
) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!("{file}:{line}: {message}"),
        import,
        target: target.map(ToOwned::to_owned),
    }
}

pub(super) fn unknown_peer(
    relations: &[SqlRelationPredicateFact],
    index: usize,
    catalog: &SchemaCatalog,
) -> bool {
    relations
        .iter()
        .enumerate()
        .any(|(other, peer)| other != index && !known_columns(catalog, &peer.table))
}
