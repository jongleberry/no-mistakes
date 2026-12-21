use super::{Compiled, Requirement, RULE_ID};
use no_mistakes_postgres_engine::{
    CatalogObjectRef, CatalogTable, CatalogTrigger, SchemaCatalog, TriggerEvent, TriggerTiming,
};
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};

pub fn evaluate(compiled: &Compiled, catalog: &SchemaCatalog) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    let mut deferred = Vec::new();
    for table in catalog.logical_tables() {
        if !catalog.has_trigger_inventory(&table.name) || !catalog.has_column_inventory(&table.name)
        {
            let object = CatalogObjectRef::Table(table.name.clone());
            deferred.extend(
                compiled
                    .allow
                    .matching_objects([&object])
                    .enumerate()
                    .filter_map(|(index, matched)| matched.then_some(index)),
            );
        }
        if !catalog.has_trigger_inventory(&table.name) {
            continue;
        }
        for requirement in &compiled.requirements {
            findings.extend(findings_for(
                catalog,
                &compiled.schema_catalog_path,
                table,
                &compiled.requirements,
                requirement,
            ));
        }
    }
    let mut findings = compiled.allow.clone().apply_with(
        &compiled.schema_catalog_path,
        findings,
        |finding| finding,
        |finding| finding,
        &deferred,
    );
    sort_findings(&mut findings);
    findings
}

fn findings_for(
    catalog: &SchemaCatalog,
    catalog_path: &str,
    table: &CatalogTable,
    requirements: &[Requirement],
    requirement: &Requirement,
) -> Vec<RuleFinding> {
    let object = CatalogObjectRef::Table(table.name.clone());
    let has_column = table
        .columns
        .iter()
        .any(|column| column.name == requirement.column);
    if !has_column {
        if !catalog.has_column_inventory(&table.name) {
            return Vec::new();
        }
        return table
            .triggers
            .iter()
            .filter(|trigger| {
                same_function(trigger, requirement)
                    && !requirements.iter().any(|other| {
                        other.column != requirement.column
                            && table
                                .columns
                                .iter()
                                .any(|column| column.name == other.column)
                            && covers(trigger, other, &table.name)
                    })
            })
            .map(|trigger| {
                catalog.schema_finding(
                    RULE_ID,
                    catalog_path,
                    &object,
                    &format!(
                        "trigger {} executes {}() but the table has no {} column",
                        trigger.name, requirement.function, requirement.column
                    ),
                )
            })
            .collect();
    }
    let mut column_lists = Vec::new();
    let mut parse_error = None;
    for trigger in &table.triggers {
        match matches_trigger(trigger, requirement, &table.name) {
            Ok(true) if covers_columns(trigger, requirement) => return Vec::new(),
            Ok(true) => column_lists.push(trigger),
            Ok(false) => {}
            Err(error) => {
                parse_error = Some(format!(
                    "cannot analyze WHEN for trigger {}: {error}",
                    trigger.name
                ));
            }
        }
    }
    if let Some(message) = parse_error {
        return vec![catalog.schema_finding(RULE_ID, catalog_path, &object, &message)];
    }
    if let [trigger] = column_lists.as_slice() {
        let columns = trigger.update_columns.join(", ");
        return vec![catalog.schema_finding(
            RULE_ID,
            catalog_path,
            &object,
            &format!(
                "trigger {} executes {}() only for UPDATE OF {columns}; it must fire on every UPDATE",
                trigger.name, requirement.function
            ),
        )];
    }
    vec![catalog.schema_finding(
        RULE_ID,
        catalog_path,
        &object,
        &format!(
            "table has column {} but no {} trigger executing {}()",
            requirement.column,
            requirement_label(requirement, &table.name),
            requirement.function
        ),
    )]
}

fn covers(trigger: &CatalogTrigger, requirement: &Requirement, table: &str) -> bool {
    covers_columns(trigger, requirement)
        && matches_trigger(trigger, requirement, table).unwrap_or(false)
}

fn covers_columns(trigger: &CatalogTrigger, requirement: &Requirement) -> bool {
    requirement.allow_column_list
        || !requirement.events.contains(&TriggerEvent::Update)
        || trigger.update_columns.is_empty()
}

fn matches_trigger(
    trigger: &CatalogTrigger,
    requirement: &Requirement,
    table: &str,
) -> Result<bool, sqlparser::parser::ParserError> {
    if !trigger.matches(
        &requirement.function,
        requirement.timing,
        &requirement.events,
        requirement.for_each_row,
    ) {
        return Ok(false);
    }
    match (requirement.when_by_table.get(table), &trigger.when) {
        (None, None) => Ok(true),
        (Some(expected), Some(actual)) => Ok(super::predicate::parse(actual)? == *expected),
        _ => Ok(false),
    }
}

fn same_function(trigger: &CatalogTrigger, requirement: &Requirement) -> bool {
    trigger.function == requirement.function
}

fn requirement_label(requirement: &Requirement, table: &str) -> String {
    let timing = match requirement.timing {
        TriggerTiming::Before => "BEFORE",
        TriggerTiming::After => "AFTER",
        TriggerTiming::InsteadOf => "INSTEAD OF",
    };
    let events = requirement
        .events
        .iter()
        .map(|event| match event {
            TriggerEvent::Insert => "INSERT",
            TriggerEvent::Update => "UPDATE",
            TriggerEvent::Delete => "DELETE",
            TriggerEvent::Truncate => "TRUNCATE",
        })
        .collect::<Vec<_>>()
        .join(" OR ");
    let each = if requirement.for_each_row {
        "FOR EACH ROW"
    } else {
        "FOR EACH STATEMENT"
    };
    let label = format!("{timing} {events} {each}");
    match requirement.when_by_table.get(table) {
        Some(expr) => format!("{label} WHEN ({expr})"),
        None => label,
    }
}
