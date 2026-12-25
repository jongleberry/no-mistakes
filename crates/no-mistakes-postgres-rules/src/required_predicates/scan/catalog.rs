use super::super::{CompiledOptions, RULE_ID};
use super::check::{self, exempt};
use no_mistakes_postgres_engine::{
    catalog_finding, AllowList, CatalogObjectRef, PartitionKey, PartitionKeyElement,
    PartitionStrategy, RelationKind, SchemaCatalog, SqlRelationPredicateFact,
};
use no_mistakes_rule_kernel::config_entries::stale_message;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

pub fn catalog_findings(
    path: &str,
    catalog: &SchemaCatalog,
    opts: &CompiledOptions,
) -> Vec<RuleFinding> {
    let tables: Vec<_> = catalog
        .logical_tables()
        .filter(|table| table.relation_kind == RelationKind::PartitionedTable)
        .collect();
    let mut expressions = Vec::new();
    let mut findings = Vec::new();
    for table in &tables {
        if exempt(&table.name, &opts.partition_key_exemptions) {
            continue;
        }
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
            findings.push(finding(
                "partitioned table is missing physicalPartition.key; refresh the schema catalog",
            ));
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
            expressions.push(finding(&format!("cannot derive a column from partition key expression {}; add a partitionKeyExemptions entry for {}", expression.join(", "), table.name)));
        }
    }
    findings.extend(
        AllowList::compile(RULE_ID, opts.allow.clone())
            .expect("allow entries were validated")
            .with_config_entries(opts.config.clone())
            .apply(expressions),
    );
    // Qualified and unqualified membership is indexed once, without cloning the catalog per exemption.
    let names: BTreeSet<_> = tables
        .iter()
        .flat_map(|table| [table.name.as_str(), unqualified(&table.name)])
        .collect();
    for (index, entry) in opts.partition_key_exemptions.iter().enumerate() {
        if !names.contains(entry.table.as_str()) {
            let option = "partitionKeyExemptions";
            let message = stale_message(RULE_ID, option, &entry.table);
            let target = CatalogObjectRef::Table(entry.table.clone()).to_string();
            findings.push(
                opts.config
                    .finding(RULE_ID, (option, index), message, target),
            );
        }
    }
    findings
}

pub(super) fn partition_columns<'a>(
    file: &str,
    relation: &SqlRelationPredicateFact,
    word: &str,
    opts: &CompiledOptions,
    catalog: Option<&'a SchemaCatalog>,
    columns: &BTreeSet<String>,
) -> Vec<(&'a str, RuleFinding)> {
    let Some(catalog) = catalog else {
        return Vec::new();
    };
    if exempt(&relation.table, &opts.partition_key_exemptions) {
        return Vec::new();
    }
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
    key.elements.iter().filter_map(column_element)
        .filter(|required| !columns.contains(*required))
        .map(|required| {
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

fn unqualified(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

#[cfg(test)]
mod tests;
