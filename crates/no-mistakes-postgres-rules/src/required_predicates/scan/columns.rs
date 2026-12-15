use super::super::{CompiledOptions, PartitionExemption};
use super::sql_finding;
use no_mistakes_postgres_engine::{SchemaCatalog, SqlRelationPredicateFact, SqlSelectFact};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

mod aliases;
mod join_aliases;
mod pending;
pub(super) use aliases::unqualified_candidate;
use aliases::{known_columns, Occurrence};
use pending::{resolve_pending_comparisons, resolve_unqualified};

pub(in super::super) struct EffectiveColumns {
    pub(in super::super) present: BTreeSet<String>,
    pub(in super::super) uncertain: BTreeSet<String>,
    pub(in super::super) unresolved_alias: bool,
}

pub(in super::super) fn effective_columns(
    relations: &[SqlRelationPredicateFact],
    index: usize,
    catalog: Option<&SchemaCatalog>,
) -> EffectiveColumns {
    let relation = &relations[index];
    let target = Occurrence::with_join(relations, index, catalog);
    let mut uncertain = aliases::uncertain_physical_names(&target);
    let unresolved_alias =
        aliases::record_unresolved_aliases(relation, catalog, &target, &mut uncertain);
    let mut columns = EffectiveColumns {
        present: relation
            .constrained_columns
            .iter()
            .filter_map(|column| target.physical_name(column).map(str::to_owned))
            .collect(),
        uncertain,
        unresolved_alias,
    };
    let Some(catalog) = catalog else {
        pending::record_absent_catalog(
            &target,
            &relation.pending_comparisons,
            &mut columns.uncertain,
        );
        pending::apply_inner_scope(relations, index, None, &mut columns);
        return columns;
    };
    if !relation.unqualified_columns.is_empty()
        || !relation.pending_comparisons.is_empty()
        || !relation.join_scoped_columns.is_empty()
    {
        let peers: Vec<_> = relations
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index)
            .map(|(other, _)| Occurrence::with_join(relations, other, Some(catalog)))
            .collect();
        for column in &relation.unqualified_columns {
            resolve_unqualified(
                &target,
                &peers,
                catalog,
                column,
                false,
                &mut columns.present,
                &mut columns.uncertain,
            );
        }
        resolve_pending_comparisons(
            relations,
            index,
            &target,
            &peers,
            catalog,
            &mut columns.present,
            &mut columns.uncertain,
        );
    }
    pending::apply_inner_scope(relations, index, Some(catalog), &mut columns);
    columns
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
            if !contains_predicate(select, &relation.table, required) {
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

pub(super) fn contains_predicate(select: &SqlSelectFact, table: &str, required: &str) -> bool {
    let needle = normalize(required);
    if let Some(column) = needle.strip_suffix(" is null").filter(|name| {
        !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    }) {
        let mut matches = select
            .relations
            .iter()
            .filter(|r| r.table.eq_ignore_ascii_case(table))
            .peekable();
        if matches.peek().is_some() {
            return matches.all(|r| r.null_columns.iter().any(|name| name == column));
        }
    }
    normalize(&select.predicate_sql).contains(&needle)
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

pub(super) fn unknown_peer(
    relations: &[SqlRelationPredicateFact],
    index: usize,
    catalog: &SchemaCatalog,
) -> bool {
    relations
        .iter()
        .enumerate()
        .any(|(other, peer)| other != index && !known_columns(catalog, peer))
}
