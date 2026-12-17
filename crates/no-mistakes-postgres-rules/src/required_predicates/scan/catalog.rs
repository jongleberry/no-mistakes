use super::super::{CompiledOptions, RULE_ID};
use super::check::{self, exempt};
use no_mistakes_postgres_engine::{
    catalog_finding, AllowList, CatalogObjectRef, PartitionKey, PartitionKeyElement,
    PartitionStrategy, RelationKind, SchemaCatalog, SqlRelationPredicateFact,
};
use no_mistakes_rule_kernel::{allow_usage::AllowUsage, finding::RuleFinding};

pub fn catalog_findings(
    path: &str,
    catalog: &SchemaCatalog,
    opts: &CompiledOptions,
    partition_usage: &AllowUsage,
    allow_usage: &AllowUsage,
) -> Vec<RuleFinding> {
    let tables: Vec<_> = catalog
        .logical_tables()
        .filter(|table| table.relation_kind == RelationKind::PartitionedTable)
        .collect();
    let mut expressions = Vec::new();
    let mut findings = Vec::new();
    for table in &tables {
        let object = CatalogObjectRef::Table(table.name.clone());
        let location = catalog.migration_table_location(&table.name);
        let finding = |message: &str| {
            let file = location.map_or(path, |location| &location.file);
            let mut finding = catalog_finding(RULE_ID, file, &object, message);
            if let Some(location) = location {
                finding.line = location.line;
            }
            finding
        };
        let Some(key) = &table.partition_key else {
            // Replay withholds unproven keys and reports the gap separately.
            if catalog.is_migration_only() || catalog.skipped().dropped_partition(&table.name) {
                continue;
            }
            if exempt(&table.name, &opts.partition_key_exemptions) {
                mark_exemptions(&table.name, opts, partition_usage);
            } else {
                findings.push(finding(
                    "partitioned table is missing physicalPartition.key; refresh the schema catalog",
                ));
            }
            continue;
        };
        if default_leaf_only_range(key) {
            continue;
        }
        let expression: Vec<_> = key
            .elements
            .iter()
            .filter_map(|element| match element {
                PartitionKeyElement::Expression(expression) => Some(expression.as_str()),
                _ => None,
            })
            .collect();
        if !expression.is_empty() {
            if exempt(&table.name, &opts.partition_key_exemptions) {
                mark_exemptions(&table.name, opts, partition_usage);
            } else {
                expressions.push(finding(&format!("cannot derive a column from partition key expression {}; add a partitionKeyExemptions entry for {}", expression.join(", "), table.name)));
            }
        }
    }
    let allowlist =
        AllowList::compile(RULE_ID, opts.allow.clone()).expect("allow entries were validated");
    findings.extend(expressions.into_iter().filter(|finding| {
        let Some(target) = finding.target.as_deref() else {
            return true;
        };
        !allow_usage.suppress(allowlist.matching_entries([target]))
    }));
    findings
}

fn mark_exemptions(table: &str, opts: &CompiledOptions, usage: &AllowUsage) {
    usage.suppress(
        opts.partition_key_exemptions
            .iter()
            .map(|entry| exempt(table, std::slice::from_ref(entry))),
    );
}

pub(super) fn partition_columns<'a>(
    file: &str,
    relation: &SqlRelationPredicateFact,
    word: &str,
    opts: &CompiledOptions,
    catalog: Option<&'a SchemaCatalog>,
    evidence: &super::columns::EffectiveColumns,
    partition_usage: &AllowUsage,
) -> Vec<(&'a str, RuleFinding)> {
    let columns = &evidence.present;
    let proven =
        |required: &str| !evidence.unresolved_alias && !evidence.uncertain.contains(required);
    let Some(catalog) = catalog else {
        return Vec::new();
    };
    let Some(table) = catalog.relation(&relation.table) else {
        return Vec::new();
    };
    if table.relation_kind != RelationKind::PartitionedTable {
        return Vec::new();
    }
    let Some(key) = table
        .partition_key
        .as_ref()
        .filter(|key| !default_leaf_only_range(key))
    else {
        return Vec::new();
    };
    let missing = key
        .elements
        .iter()
        .filter_map(column_element)
        .filter(|required| !columns.contains(*required))
        .collect::<Vec<_>>();
    if missing.is_empty() {
        return Vec::new();
    }
    if exempt(&relation.table, &opts.partition_key_exemptions) {
        if missing.iter().any(|required| proven(required)) {
            mark_exemptions(&relation.table, opts, partition_usage);
        }
        return Vec::new();
    }
    missing.into_iter().map(|required| {
            (required, super::sql_finding(
                file,
                relation.line.max(1),
                &format!(
                    "{word} reads partitioned table {} without constraining partition key column {required}; add a predicate on {required} or add a partitionKeyExemptions entry",
                    relation.table
                ),
                Some(relation.table.as_str()),
                Some(check::import_for(relation, required)),
            ))
        })
        .collect()
}

pub(super) fn default_leaf_only_range(key: &PartitionKey) -> bool {
    key.strategy == PartitionStrategy::Range && key.default_leaf_only == Some(true)
}

pub(super) fn column_element(element: &PartitionKeyElement) -> Option<&str> {
    match element {
        PartitionKeyElement::Column(column) => Some(column.as_str()),
        PartitionKeyElement::Expression(_) => None,
    }
}

#[cfg(test)]
mod tests;
